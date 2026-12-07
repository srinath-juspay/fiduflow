//! SeaORM implementation of FlowStore.

use crate::conversions::{
    context_to_model, entity_to_model, message_to_model, model_to_context, model_to_entity,
    model_to_message,
};
use crate::models::{events, flow_context, upi_txn};
use chrono::Utc;
use psp_flow::values::TxnId;
use psp_persistence::context::{FlowContext, Segment};
use psp_persistence::entity::EntitySnapshot;
use psp_persistence::{MessageRecord, MessageStatus};
use psp_persistence::store::FlowStore;
use sea_orm::ActiveValue::Set;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter,
    QueryOrder,
};
use thiserror::Error;
use uuid::Uuid;

/// Errors from the SeaORM store.
#[derive(Debug, Error)]
pub enum StoreError {
    #[error("Database error: {0}")]
    Db(#[from] DbErr),
    #[error("Conversion error: {0}")]
    Conversion(#[from] crate::conversions::ConversionError),
    #[error("Message not found: {0}")]
    MessageNotFound(String),
}

/// SeaORM implementation of FlowStore.
pub struct SeaFlowStore {
    db: DatabaseConnection,
}

impl SeaFlowStore {
    /// Create a new store with the given database connection.
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    /// Get the underlying database connection.
    pub fn db(&self) -> &DatabaseConnection {
        &self.db
    }

    /// Create the database schema.
    ///
    /// This should be called once when setting up the database.
    pub async fn create_schema(&self) -> Result<(), StoreError> {
        use sea_orm::ConnectionTrait;

        // Create upi_txn table
        self.db
            .execute_unprepared(
                r#"
            CREATE TABLE IF NOT EXISTS upi_txn (
                id INTEGER PRIMARY KEY,
                state TEXT NOT NULL,
                payer INTEGER NOT NULL,
                payee INTEGER,
                amount INTEGER,
                mpin INTEGER,
                debit_ref INTEGER,
                credit_ref INTEGER,
                failure_reason TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )
            "#,
            )
            .await?;

        // Create events table with classification columns
        // id is a GUID (TEXT), assigned by store on insert
        // Messages are ordered by created_at timestamp
        self.db
            .execute_unprepared(
                r#"
            CREATE TABLE IF NOT EXISTS events (
                id TEXT PRIMARY KEY,
                txn_id INTEGER NOT NULL,
                -- Classification
                source TEXT NOT NULL,
                target TEXT NOT NULL,
                method TEXT NOT NULL,
                -- Correlation
                in_response_to TEXT,
                expects_async INTEGER NOT NULL DEFAULT 0,
                -- Payload
                message_type TEXT NOT NULL,
                message_body TEXT NOT NULL,
                -- Status
                status TEXT NOT NULL,
                created_at TEXT NOT NULL,
                completed_at TEXT,
                FOREIGN KEY (txn_id) REFERENCES upi_txn(id)
            )
            "#,
            )
            .await?;

        // Create flow_context table (with JSON data column)
        self.db
            .execute_unprepared(
                r#"
            CREATE TABLE IF NOT EXISTS flow_context (
                txn_id INTEGER PRIMARY KEY,
                data TEXT NOT NULL,
                FOREIGN KEY (txn_id) REFERENCES upi_txn(id)
            )
            "#,
            )
            .await?;

        // Create indexes
        self.db
            .execute_unprepared("CREATE INDEX IF NOT EXISTS idx_events_txn_id ON events(txn_id)")
            .await?;
        self.db
            .execute_unprepared(
                "CREATE INDEX IF NOT EXISTS idx_events_created_at ON events(txn_id, created_at)",
            )
            .await?;
        self.db
            .execute_unprepared("CREATE INDEX IF NOT EXISTS idx_upi_txn_state ON upi_txn(state)")
            .await?;

        Ok(())
    }
}

impl FlowStore for SeaFlowStore {
    type Error = StoreError;

    async fn save_entity(&self, id: TxnId, entity: &EntitySnapshot) -> Result<(), Self::Error> {
        let model = entity_to_model(id, entity);

        // Try to find existing record
        let existing = upi_txn::Entity::find_by_id(id.0 as i64)
            .one(&self.db)
            .await?;

        if existing.is_some() {
            // Update existing record
            let mut update_model = model;
            update_model.created_at = sea_orm::ActiveValue::NotSet; // Don't update created_at
            update_model.updated_at = Set(Utc::now());
            update_model.update(&self.db).await?;
        } else {
            // Insert new record
            model.insert(&self.db).await?;
        }

        Ok(())
    }

    async fn load_entity(&self, id: TxnId) -> Result<Option<EntitySnapshot>, Self::Error> {
        let model = upi_txn::Entity::find_by_id(id.0 as i64)
            .one(&self.db)
            .await?;

        match model {
            Some(m) => Ok(Some(model_to_entity(&m)?)),
            None => Ok(None),
        }
    }

    async fn insert_message(
        &self,
        txn_id: TxnId,
        message: MessageRecord,
    ) -> Result<MessageRecord, Self::Error> {
        // Generate a GUID for the new message
        let id = Uuid::new_v4().to_string();
        let model = message_to_model(txn_id, id.clone(), &message);
        model.insert(&self.db).await?;
        // Return the message with the assigned ID
        Ok(message.with_id(id))
    }

    async fn update_message_status(
        &self,
        message_id: &str,
        status: MessageStatus,
    ) -> Result<(), Self::Error> {
        let record = events::Entity::find_by_id(message_id.to_string())
            .one(&self.db)
            .await?
            .ok_or_else(|| StoreError::MessageNotFound(message_id.to_string()))?;

        let mut update: events::ActiveModel = record.into();
        update.status = Set(status.as_str().to_string());

        // Set completed_at timestamp when marking as completed
        if status == MessageStatus::Completed {
            update.completed_at = Set(Some(Utc::now()));
        }

        update.update(&self.db).await?;
        Ok(())
    }

    async fn load_messages(&self, txn_id: TxnId) -> Result<Vec<MessageRecord>, Self::Error> {
        let models = events::Entity::find()
            .filter(events::Column::TxnId.eq(txn_id.0 as i64))
            .order_by_asc(events::Column::CreatedAt)
            .all(&self.db)
            .await?;

        models
            .iter()
            .map(|m| model_to_message(m).map_err(StoreError::from))
            .collect()
    }

    async fn pending_message(&self, txn_id: TxnId) -> Result<Option<MessageRecord>, Self::Error> {
        let model = events::Entity::find()
            .filter(events::Column::TxnId.eq(txn_id.0 as i64))
            .filter(events::Column::Status.eq(MessageStatus::Pending.as_str()))
            .order_by_asc(events::Column::CreatedAt)
            .one(&self.db)
            .await?;

        match model {
            Some(m) => Ok(Some(model_to_message(&m)?)),
            None => Ok(None),
        }
    }

    async fn save_context(&self, id: TxnId, ctx: &FlowContext) -> Result<(), Self::Error> {
        let model = context_to_model(id, ctx);

        // Try to find existing record
        let existing = flow_context::Entity::find_by_id(id.0 as i64)
            .one(&self.db)
            .await?;

        if existing.is_some() {
            model.update(&self.db).await?;
        } else {
            model.insert(&self.db).await?;
        }

        Ok(())
    }

    async fn load_context(&self, id: TxnId) -> Result<FlowContext, Self::Error> {
        let model = flow_context::Entity::find_by_id(id.0 as i64)
            .one(&self.db)
            .await?;

        match model {
            Some(m) => Ok(model_to_context(&m)?),
            None => Ok(FlowContext::default()),
        }
    }

    async fn find_pending(&self) -> Result<Vec<TxnId>, Self::Error> {
        let terminal_states = ["Success", "Failed", "Reversed", "Abandoned"];

        let models = upi_txn::Entity::find()
            .filter(
                terminal_states
                    .iter()
                    .fold(sea_orm::Condition::all(), |cond, state| {
                        cond.add(upi_txn::Column::State.ne(*state))
                    }),
            )
            .all(&self.db)
            .await?;

        Ok(models.iter().map(|m| TxnId(m.id as u64)).collect())
    }

    async fn find_by_state(&self, state: Segment) -> Result<Vec<TxnId>, Self::Error> {
        let models = upi_txn::Entity::find()
            .filter(upi_txn::Column::State.eq(state.as_str()))
            .all(&self.db)
            .await?;

        Ok(models.iter().map(|m| TxnId(m.id as u64)).collect())
    }
}

#[cfg(all(test, feature = "sqlite"))]
mod tests {
    use super::*;
    use psp_flow::persist::UserCommand;
    use psp_flow::values::*;
    use psp_persistence::entity::InitiatedEntity;
    use psp_persistence::{Actor, Method};
    use sea_orm::Database;

    async fn setup_test_db() -> SeaFlowStore {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let store = SeaFlowStore::new(db);
        store.create_schema().await.unwrap();
        store
    }

    #[tokio::test]
    async fn test_save_load_entity() {
        let store = setup_test_db().await;
        let id = TxnId(1);
        let entity = EntitySnapshot::Initiated(InitiatedEntity {
            id,
            payer: PayerId(42),
        });

        store.save_entity(id, &entity).await.unwrap();
        let loaded = store.load_entity(id).await.unwrap();

        assert_eq!(loaded, Some(entity));
    }

    #[tokio::test]
    async fn test_insert_load_message() {
        let store = setup_test_db().await;
        let txn_id = TxnId(1);

        // First save the entity (foreign key constraint)
        let entity = EntitySnapshot::Initiated(InitiatedEntity {
            id: txn_id,
            payer: PayerId(42),
        });
        store.save_entity(txn_id, &entity).await.unwrap();

        let cmd = UserCommand::GetPaymentIntent { payer: PayerId(42) };
        // Request to user, expects async response
        let message = MessageRecord::request_to_user_async(
            cmd.event_type(),
            serde_json::to_value(&cmd).unwrap(),
        );
        let inserted = store.insert_message(txn_id, message).await.unwrap();

        // Verify message got an ID assigned
        assert!(inserted.id.is_some());

        let messages = store.load_messages(txn_id).await.unwrap();
        assert_eq!(messages.len(), 1);
        assert!(messages[0].id.is_some());
        assert_eq!(messages[0].message_type, "GetPaymentIntent");
        assert_eq!(messages[0].source, Actor::ThisSystem);
        assert_eq!(messages[0].target, Actor::User);
        assert_eq!(messages[0].method, Method::Request);
        assert!(messages[0].expects_async);
    }

    #[tokio::test]
    async fn test_update_message_status() {
        let store = setup_test_db().await;
        let txn_id = TxnId(1);

        // First save the entity (foreign key constraint)
        let entity = EntitySnapshot::Initiated(InitiatedEntity {
            id: txn_id,
            payer: PayerId(42),
        });
        store.save_entity(txn_id, &entity).await.unwrap();

        let cmd = UserCommand::GetPaymentIntent { payer: PayerId(42) };
        let message = MessageRecord::request_to_user_async(
            cmd.event_type(),
            serde_json::to_value(&cmd).unwrap(),
        );
        let inserted = store.insert_message(txn_id, message).await.unwrap();
        let message_id = inserted.id();

        // Verify initial status is Pending
        let pending = store.pending_message(txn_id).await.unwrap();
        assert!(pending.is_some());
        assert_eq!(pending.unwrap().status, MessageStatus::Pending);

        // Update status to Completed
        store
            .update_message_status(message_id, MessageStatus::Completed)
            .await
            .unwrap();

        // Verify no pending messages
        let pending = store.pending_message(txn_id).await.unwrap();
        assert!(pending.is_none());

        // Verify message status is now Completed
        let messages = store.load_messages(txn_id).await.unwrap();
        assert_eq!(messages[0].status, MessageStatus::Completed);
    }

    #[tokio::test]
    async fn test_find_pending() {
        let store = setup_test_db().await;

        // Create a pending transaction
        let id1 = TxnId(1);
        let entity1 = EntitySnapshot::Initiated(InitiatedEntity {
            id: id1,
            payer: PayerId(42),
        });
        store.save_entity(id1, &entity1).await.unwrap();

        // Create a terminal transaction
        let id2 = TxnId(2);
        let entity2 = EntitySnapshot::Abandoned(psp_persistence::entity::AbandonedEntity {
            id: id2,
            payer: PayerId(43),
        });
        store.save_entity(id2, &entity2).await.unwrap();

        let pending = store.find_pending().await.unwrap();
        assert_eq!(pending, vec![id1]);
    }

    #[tokio::test]
    async fn test_save_load_context_with_data() {
        let store = setup_test_db().await;
        let id = TxnId(1);

        // First save the entity (foreign key constraint)
        let entity = EntitySnapshot::Initiated(InitiatedEntity {
            id,
            payer: PayerId(42),
        });
        store.save_entity(id, &entity).await.unwrap();

        // Save context with error reason
        let ctx = FlowContext::AtShowError { reason: Reason::InvalidAmount };
        store.save_context(id, &ctx).await.unwrap();

        // Load and verify
        let loaded = store.load_context(id).await.unwrap();
        assert_eq!(loaded, ctx);

        // Update context with different variant
        let ctx2 = FlowContext::AtNotifyFailed { reason: Reason::BankDeclined };
        store.save_context(id, &ctx2).await.unwrap();

        // Load and verify update
        let loaded2 = store.load_context(id).await.unwrap();
        assert_eq!(loaded2, ctx2);
    }

    #[tokio::test]
    async fn test_load_default_context() {
        let store = setup_test_db().await;
        let id = TxnId(999);

        // Load context for non-existent transaction
        let ctx = store.load_context(id).await.unwrap();
        assert_eq!(ctx, FlowContext::default());
        assert_eq!(ctx, FlowContext::Empty);
    }
}
