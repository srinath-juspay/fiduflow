import Aeneas
import PspFlow

/-!
# Properties of the UPI PSP pay flow

Proved against the Aeneas translation of `psp-flow` (`PspFlow/Funs.lean`), i.e. against
the same code the runtime executes. Nothing here is a hand-written model: the wait points,
their `event`/`resume` functions, `initial`, `event`, `deliver` and
`generated.machine_gen.events.AnyEvent.is_user_notification` are all generated.

Each wait point's `resume` takes exactly the response type of its event, so "every response
is handled" (the old P3) is now a typing fact; what remains to prove about the boundary is
that `deliver` only ever calls `resume` (`deliver_sound`).

## Parameterized by FlowConfig

All properties are proved for ALL possible `FlowConfig` values via universal quantification.
The config parameter affects branching in `AtCollectMpin` (HighValueMode) and `AtAwaitDeemed`
(DeemedPolicy), but the proofs hold regardless of config.

Conventions: Aeneas wraps every function in its `Result` monad (`ok`/`fail`/`div`); the
Rust `Result<Next, Mismatch>` of `deliver` appears inside it as `core.result.Result`.
-/

open Aeneas Aeneas.Std Result

set_option maxHeartbeats 800000
set_option linter.unusedTactic false

namespace psp_flow
-- Use the new module structure
open generated.machine_gen.machine generated.machine_gen.events generated.entity values
open driver_framework.machine

/-- One typed step: the wait point `s` resumed with a response of its event's type, using config `cfg`. -/
inductive Steps (cfg : FlowConfig) : PayerPay → Next PayerPay (Txn Terminal) → Prop
  | atInit {w r n} : generated.machine_gen.machine.AtInit.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigInitPayerId.resume w r cfg = ok n → Steps cfg (.AtInit w) n
  | atGetPaymentIntent {w r n} : generated.machine_gen.machine.AtGetPaymentIntent.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigGetPaymentIntentRawIntent.resume w r cfg = ok n → Steps cfg (.AtGetPaymentIntent w) n
  | atShowError {w r n} : generated.machine_gen.machine.AtShowError.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigShowErrorTuple.resume w r cfg = ok n → Steps cfg (.AtShowError w) n
  | atCollectMpin {w r n} : generated.machine_gen.machine.AtCollectMpin.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigCollectMpinMpin.resume w r cfg = ok n → Steps cfg (.AtCollectMpin w) n
  | atAwaitOtp {w r n} : generated.machine_gen.machine.AtAwaitOtp.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitOtpOtpResult.resume w r cfg = ok n → Steps cfg (.AtAwaitOtp w) n
  | atAwaitApproval {w r n} : generated.machine_gen.machine.AtAwaitApproval.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitApprovalApprovalResult.resume w r cfg = ok n → Steps cfg (.AtAwaitApproval w) n
  | atReqPay {w r n} : generated.machine_gen.machine.AtReqPay.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigReqPayReqPayResponse.resume w r cfg = ok n → Steps cfg (.AtReqPay w) n
  | atNotifyRejected {w r n} : generated.machine_gen.machine.AtNotifyRejected.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume w r cfg = ok n → Steps cfg (.AtNotifyRejected w) n
  | atAwaitCallback {w r n} : generated.machine_gen.machine.AtAwaitCallback.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitCallbackCallback.resume w r cfg = ok n → Steps cfg (.AtAwaitCallback w) n
  | atNotifySuccess {w r n} : generated.machine_gen.machine.AtNotifySuccess.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume w r cfg = ok n → Steps cfg (.AtNotifySuccess w) n
  | atNotifyFailed {w r n} : generated.machine_gen.machine.AtNotifyFailed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume w r cfg = ok n → Steps cfg (.AtNotifyFailed w) n
  | atNotifyProcessing {w r n} : generated.machine_gen.machine.AtNotifyProcessing.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume w r cfg = ok n → Steps cfg (.AtNotifyProcessing w) n
  | atAwaitDeemed {w r n} : generated.machine_gen.machine.AtAwaitDeemed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitDeemedResolutionResolution.resume w r cfg = ok n → Steps cfg (.AtAwaitDeemed w) n
  | atEscalateToOps {w r n} : generated.machine_gen.machine.AtEscalateToOps.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigEscalateToOpsOpsDecision.resume w r cfg = ok n → Steps cfg (.AtEscalateToOps w) n
  | atNotifyConfirmed {w r n} : generated.machine_gen.machine.AtNotifyConfirmed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume w r cfg = ok n → Steps cfg (.AtNotifyConfirmed w) n
  | atNotifyDeemedReversed {w r n} : generated.machine_gen.machine.AtNotifyDeemedReversed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume w r cfg = ok n → Steps cfg (.AtNotifyDeemedReversed w) n
  | atNotifyReversalStart {w r n} : generated.machine_gen.machine.AtNotifyReversalStart.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume w r cfg = ok n → Steps cfg (.AtNotifyReversalStart w) n
  | atAwaitForcedReversal {w r n} : generated.machine_gen.machine.AtAwaitForcedReversal.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitForcedReversalTuple.resume w r cfg = ok n → Steps cfg (.AtAwaitForcedReversal w) n
  | atNotifyReversed {w r n} : generated.machine_gen.machine.AtNotifyReversed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume w r cfg = ok n → Steps cfg (.AtNotifyReversed w) n

/-- A complete run: the interactions performed from `s` until the terminal entity `t`, using config `cfg`. -/
inductive Reaches (cfg : FlowConfig) : PayerPay → List AnyEvent → Txn Terminal → Prop
  | done {s e t} :
      event s = ok e → Steps cfg s (Next.Done t) → Reaches cfg s [e] t
  | wait {s e s' evs t} :
      event s = ok e → Steps cfg s (Next.Wait s') → Reaches cfg s' evs t → Reaches cfg s (e :: evs) t

/-! ## The boundary: `deliver` is sound with respect to the typed steps -/

theorem bind_ok_inv {α β : Type} {m : Result α} {f : α → Result β} {y : β}
    (h : (do let x ← m; f x) = ok y) : ∃ x, m = ok x ∧ f x = ok y := by
  cases m <;> simp_all

theorem deliver_sound {cfg s r n} (h : deliver s r cfg = ok (core.result.Result.Ok n)) : Steps cfg s n := by
  cases s <;> cases r <;> simp only [generated.machine_gen.machine.deliver] at h <;> (first | (simp at h; done) | skip)
  all_goals (obtain ⟨x, hx, hfx⟩ := bind_ok_inv h; simp at hfx; subst hfx; constructor; exact hx)

-- The simp set that evaluates the generated code once the wait point is a constructor.
attribute [local simp] generated.machine_gen.machine.event generated.machine_gen.machine.initial generated.machine_gen.machine.deliver generated.machine_gen.events.AnyEvent.is_user_notification
  generated.machine_gen.machine.AtInit.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigInitPayerId.resume generated.machine_gen.machine.AtInit.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigInitPayerId.event
  generated.machine_gen.machine.AtGetPaymentIntent.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigGetPaymentIntentRawIntent.resume generated.machine_gen.machine.AtShowError.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigShowErrorTuple.resume generated.machine_gen.machine.AtCollectMpin.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigCollectMpinMpin.resume
  generated.machine_gen.machine.AtAwaitOtp.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitOtpOtpResult.resume
  generated.machine_gen.machine.AtAwaitApproval.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitApprovalApprovalResult.resume
  generated.machine_gen.machine.AtReqPay.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigReqPayReqPayResponse.resume
  generated.machine_gen.machine.AtNotifyRejected.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume generated.machine_gen.machine.AtAwaitCallback.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitCallbackCallback.resume generated.machine_gen.machine.AtNotifySuccess.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume generated.machine_gen.machine.AtNotifyFailed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume
  generated.machine_gen.machine.AtNotifyProcessing.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume generated.machine_gen.machine.AtAwaitDeemed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitDeemedResolutionResolution.resume
  generated.machine_gen.machine.AtEscalateToOps.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigEscalateToOpsOpsDecision.resume
  generated.machine_gen.machine.AtNotifyConfirmed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume
  generated.machine_gen.machine.AtNotifyDeemedReversed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume generated.machine_gen.machine.AtNotifyReversalStart.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume generated.machine_gen.machine.AtAwaitForcedReversal.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitForcedReversalTuple.resume
  generated.machine_gen.machine.AtNotifyReversed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.resume
  generated.machine_gen.machine.AtGetPaymentIntent.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigGetPaymentIntentRawIntent.event generated.machine_gen.machine.AtShowError.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigShowErrorTuple.event generated.machine_gen.machine.AtCollectMpin.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigCollectMpinMpin.event
  generated.machine_gen.machine.AtAwaitOtp.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitOtpOtpResult.event
  generated.machine_gen.machine.AtAwaitApproval.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitApprovalApprovalResult.event
  generated.machine_gen.machine.AtReqPay.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigReqPayReqPayResponse.event
  generated.machine_gen.machine.AtNotifyRejected.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event generated.machine_gen.machine.AtAwaitCallback.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitCallbackCallback.event generated.machine_gen.machine.AtNotifySuccess.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event generated.machine_gen.machine.AtNotifyFailed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event
  generated.machine_gen.machine.AtNotifyProcessing.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event generated.machine_gen.machine.AtAwaitDeemed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitDeemedResolutionResolution.event
  generated.machine_gen.machine.AtEscalateToOps.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigEscalateToOpsOpsDecision.event
  generated.machine_gen.machine.AtNotifyConfirmed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event
  generated.machine_gen.machine.AtNotifyDeemedReversed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event generated.machine_gen.machine.AtNotifyReversalStart.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event generated.machine_gen.machine.AtAwaitForcedReversal.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitForcedReversalTuple.event
  generated.machine_gen.machine.AtNotifyReversed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event
  values.validate_pay_intent
  generated.entity.TxnInitiated.new generated.entity.TxnInitiated.abandon generated.entity.TxnInitiated.validate
  generated.entity.TxnValidated.authenticate
  generated.entity.TxnAuthenticated.build_req_pay generated.entity.TxnAuthenticated.submit generated.entity.TxnAuthenticated.reject
  generated.entity.TxnSubmitted.succeed generated.entity.TxnSubmitted.fail generated.entity.TxnSubmitted.deem
  generated.entity.TxnDeemed.confirm generated.entity.TxnDeemed.reverse generated.entity.TxnDeemed.escalate_reversal
  generated.entity.TxnReversalPending.reversed
  generated.entity.TxnSuccess.terminal generated.entity.TxnFailed.terminal generated.entity.TxnReversed.terminal generated.entity.TxnAbandoned.terminal
  values.MAX_OPS_RETRIES values.MAX_AMOUNT_PAISE values.HIGH_VALUE_THRESHOLD
  values.can_retry values.decr_retry

/-- can_retry always succeeds and returns a Bool -/
theorem can_retry_ok {x : U8} : values.can_retry x = ok (decide (x > 0#u8)) := by
  rfl

/-- decr_retry always succeeds -/
theorem decr_retry_ok {x : U8} : values.decr_retry x = ok (core.num.U8.saturating_sub x 1#u8) := by
  rfl

/-- saturating_sub decreases the value -/
theorem saturating_sub_val {x : U8} :
    (core.num.U8.saturating_sub x 1#u8).val = Max.max 0 (x.val - 1) := by
  simp only [core.num.U8.saturating_sub, UScalar.saturating_sub, UScalar.val, BitVec.toNat_ofNat]
  have h : x.val < 256 := x.hBounds
  have h2 : Max.max 0 (x.val - 1) < 256 := by omega
  -- Need to prove: max 0 (x.bv.toNat - 1) % 2^8 = max 0 (x.bv.toNat - 1)
  have h3 : Max.max 0 (x.bv.toNat - 1) < 2^8 := by omega
  exact Nat.mod_eq_of_lt h3

/-- When retries > 0, saturating_sub gives retries - 1 -/
theorem saturating_sub_pred {x : U8} (h : x > 0#u8) :
    (core.num.U8.saturating_sub x 1#u8).val = x.val - 1 := by
  rw [saturating_sub_val]
  have hpos : 0 < x.val := h
  omega

/-- When retries > 0, subtraction succeeds -/
theorem u8_sub_one_ok {x : U8} (h : 0 < x.val) :
    ∃ z : U8, x - 1#u8 = ok z ∧ z.val = x.val - 1 := by
  have hbounds : x.val < 256 := x.hBounds
  have hlt : x.val - 1 < 256 := Nat.sub_lt_right_of_lt_add (by omega) (by omega)
  use ⟨BitVec.ofNat 8 (x.val - 1)⟩
  constructor
  · simp only [HSub.hSub, Sub.sub, UScalar.sub]
    split_ifs with hcmp
    · simp at hcmp; omega
    · rfl
  · simp only [UScalar.val]
    exact Nat.mod_eq_of_lt hlt

/-- A bind returning Wait can't equal Done -/
theorem bind_wait_ne_done {α : Type} {m : Result α} {f : α → PayerPay} {t : Txn Terminal} :
    (do let i ← m; ok (Next.Wait (f i))) ≠ ok (Next.Done t) := by
  intro h
  cases m using Result.cases with
  | ret x => simp only [bind_ok, Result.ok.injEq] at h; cases h
  | vis e k => simp only [bind_vis] at h; exact ok_not_vis h.symm
  | div => simp only [bind_div] at h; exact ok_not_div h.symm

/-- Next.Wait and Next.Done are distinct constructors -/
theorem wait_ne_done {s : PayerPay} {t : Txn Terminal} :
    Next.Wait s ≠ Next.Done t := by
  intro h; cases h

/-- AtEscalateToOps.resume never produces Next.Done -/
theorem atEscalateToOps_no_done {w : AtEscalateToOps} {r : OpsDecision} {cfg : FlowConfig} {t : Txn Terminal} :
    generated.machine_gen.machine.AtEscalateToOps.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigEscalateToOpsOpsDecision.resume w r cfg ≠ ok (Next.Done t) := by
  intro h
  simp only [generated.machine_gen.machine.AtEscalateToOps.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigEscalateToOpsOpsDecision.resume] at h
  cases r with
  | Reverse =>
    simp only at h
    have ⟨t', ht', hn⟩ := bind_ok_inv h
    simp only [Result.ok.injEq] at hn
    cases hn
  | Retry =>
    -- DSL generates: let b ← can_retry(...); if b then ... else ...
    simp only [values.can_retry, bind_ok] at h
    split_ifs at h with hcond
    · -- true branch: decr_retry and continue
      simp only [values.decr_retry, bind_ok, Result.ok.injEq] at h
      cases h
    · -- false branch: escalate to reversal
      have ⟨t', ht', hn⟩ := bind_ok_inv h
      simp only [Result.ok.injEq] at hn
      cases hn
  | Fail =>
    simp only [Result.ok.injEq] at h
    cases h

/-- Case analysis tactic -/
syntax "case_bash" : tactic
macro_rules
  | `(tactic| case_bash) => `(tactic|
      (all_goals (repeat' (split at *)))
      <;> (all_goals (try subst_vars))
      <;> (all_goals (try simp_all))
      <;> (all_goals (try (subst_vars; assumption)))
      <;> (all_goals (try scalar_tac))
      <;> (all_goals (try omega))
      <;> (all_goals (try (subst_vars; simp_all))))

/-! ## P1: the user is always told the outcome -/

-- States that reach Done are notification states
theorem done_is_notification {cfg s e t} (he : event s = ok e) (hs : Steps cfg s (Next.Done t)) :
    generated.machine_gen.events.AnyEvent.is_user_notification e = ok true := by
  cases hs with
  | atEscalateToOps hres => exfalso; exact atEscalateToOps_no_done hres
  | atNotifySuccess hres =>
    simp only [event, bind_ok, Result.ok.injEq,
      generated.machine_gen.machine.AtNotifySuccess.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event] at he
    subst he; rfl
  | atNotifyFailed hres =>
    simp only [event, bind_ok, Result.ok.injEq,
      generated.machine_gen.machine.AtNotifyFailed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event] at he
    subst he; rfl
  | atNotifyRejected hres =>
    simp only [event, bind_ok, Result.ok.injEq,
      generated.machine_gen.machine.AtNotifyRejected.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event] at he
    subst he; rfl
  | atNotifyConfirmed hres =>
    simp only [event, bind_ok, Result.ok.injEq,
      generated.machine_gen.machine.AtNotifyConfirmed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event] at he
    subst he; rfl
  | atNotifyDeemedReversed hres =>
    simp only [event, bind_ok, Result.ok.injEq,
      generated.machine_gen.machine.AtNotifyDeemedReversed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event] at he
    subst he; rfl
  | atNotifyReversed hres =>
    simp only [event, bind_ok, Result.ok.injEq,
      generated.machine_gen.machine.AtNotifyReversed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigNotifyTuple.event] at he
    subst he; rfl
  | atShowError hres =>
    simp only [event, bind_ok, Result.ok.injEq,
      generated.machine_gen.machine.AtShowError.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigShowErrorTuple.event] at he
    subst he; rfl
  -- All other cases: these wait points only produce Next.Wait, never Next.Done
  -- The hres hypothesis becomes contradictory (Next.Wait ≠ Next.Done)
  | atInit hres =>
    simp only [generated.machine_gen.machine.AtInit.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigInitPayerId.resume] at hres
    have ⟨x, _, h⟩ := bind_ok_inv hres
    simp only [Result.ok.injEq] at h
    exact False.elim (wait_ne_done h)
  | atGetPaymentIntent hres =>
    simp only [generated.machine_gen.machine.AtGetPaymentIntent.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigGetPaymentIntentRawIntent.resume] at hres
    have ⟨r, hr, hmatch⟩ := bind_ok_inv hres
    cases r with
    | Ok intent =>
      simp only at hmatch
      have ⟨txn, _, h⟩ := bind_ok_inv hmatch
      simp only [Result.ok.injEq] at h
      exact False.elim (wait_ne_done h)
    | Err reason =>
      simp only [Result.ok.injEq] at hmatch
      exact False.elim (wait_ne_done hmatch)
  | atCollectMpin hres =>
    simp only [generated.machine_gen.machine.AtCollectMpin.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigCollectMpinMpin.resume] at hres
    have ⟨x, _, h1⟩ := bind_ok_inv hres
    have ⟨y, _, h2⟩ := bind_ok_inv h1
    simp only [Result.ok.injEq] at h2
    exact False.elim (wait_ne_done h2)
  | atAwaitOtp hres =>
    simp only [generated.machine_gen.machine.AtAwaitOtp.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitOtpOtpResult.resume] at hres
    rename_i w r
    cases r <;> exact (by simp at hres)
  | atAwaitApproval hres =>
    simp only [generated.machine_gen.machine.AtAwaitApproval.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitApprovalApprovalResult.resume] at hres
    rename_i w r
    cases r <;> exact (by simp at hres)
  | atReqPay hres =>
    simp only [generated.machine_gen.machine.AtReqPay.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigReqPayReqPayResponse.resume] at hres
    rename_i w r
    cases r with
    | Ack =>
      simp only at hres
      have ⟨x, _, h⟩ := bind_ok_inv hres
      simp only [Result.ok.injEq] at h
      exact False.elim (wait_ne_done h)
    | Rejected => simp at hres
  | atAwaitCallback hres =>
    simp only [generated.machine_gen.machine.AtAwaitCallback.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitCallbackCallback.resume] at hres
    rename_i w r
    cases r with
    | Success _ => simp at hres
    | Failed _ => simp at hres
    | Deemed => simp only at hres; simp only [Result.ok.injEq] at hres; exact False.elim (wait_ne_done hres)
    | Timeout => simp at hres
  | atNotifyProcessing hres => simp at hres
  | atAwaitDeemed hres =>
    simp only [generated.machine_gen.machine.AtAwaitDeemed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitDeemedResolutionResolution.resume] at hres
    rename_i w r
    cases r with
    | DeemedSuccess _ => simp at hres
    | DeemedFailed => simp at hres
    | DeadlineExpired => have ⟨x, _, h⟩ := bind_ok_inv hres; simp only [Result.ok.injEq] at h; exact False.elim (wait_ne_done h)
  | atNotifyReversalStart hres => simp at hres
  | atAwaitForcedReversal hres => simp at hres

theorem P1_user_notified {cfg s evs t} (h : Reaches cfg s evs t) :
    ∃ e ∈ evs, generated.machine_gen.events.AnyEvent.is_user_notification e = ok true := by
  induction h with
  | done he hs => exact ⟨_, List.mem_singleton.mpr rfl, done_is_notification he hs⟩
  | wait _ _ _ ih => obtain ⟨e, hmem, hnot⟩ := ih; exact ⟨e, List.mem_cons_of_mem _ hmem, hnot⟩

/-! ## P5: NPCI is never asked to pay without authentication -/

theorem P5_reqpay_only_when_authenticated {s ev} (h : event s = ok (AnyEvent.ReqPay ev)) :
    ∃ w : AtReqPay, s = PayerPay.AtReqPay w ∧ ev.req = w.req := by
  cases s <;> simp_all; all_goals (subst_vars; rfl)

/-! ## P4: every transaction terminates -/

-- With the DSL `if` extension, AtEscalateToOps.Retry now properly decrements retries_remaining
-- or escalates when retries are exhausted. The measure includes retries_remaining.
def measure : PayerPay → Nat
  | .AtInit _ => 14
  | .AtGetPaymentIntent _ => 13
  | .AtCollectMpin _ => 12
  | .AtAwaitOtp _ => 11
  | .AtAwaitApproval _ => 11
  | .AtReqPay _ => 10
  | .AtAwaitCallback _ => 9
  | .AtNotifyProcessing _ => 8
  | .AtAwaitDeemed _ => 7
  | .AtEscalateToOps w => 3 + w.retries_remaining.val
  | .AtNotifyReversalStart _ => 2
  | .AtAwaitForcedReversal _ => 1
  | _ => 0

theorem wait_decreases {cfg s s'} (hs : Steps cfg s (Next.Wait s')) : measure s' < measure s := by
  cases hs with
  | atEscalateToOps hres =>
    rename_i w r
    simp only [generated.machine_gen.machine.AtEscalateToOps.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigEscalateToOpsOpsDecision.resume] at hres
    cases r with
    | Reverse =>
      simp only at hres
      have ⟨t, ht, hn⟩ := bind_ok_inv hres
      simp only [Result.ok.injEq, Next.Wait.injEq] at hn
      subst hn
      simp only [measure]
      have hnn : (0 : Nat) ≤ w.retries_remaining.val := Nat.zero_le _
      omega
    | Retry =>
      -- DSL generates: let b ← can_retry(...); if b = true then { decr_retry; AtEscalateToOps } else { escalate }
      simp only [values.can_retry, bind_ok] at hres
      split_ifs at hres with hcond
      · -- hcond: (w.retries_remaining > 0#u8) = true
        simp only [values.decr_retry, bind_ok, Result.ok.injEq, Next.Wait.injEq] at hres
        subst hres
        simp only [measure]
        -- Need to show that saturating_sub decreases the value
        have hpos : w.retries_remaining > 0#u8 := by simpa using hcond
        have hval : 0 < w.retries_remaining.val := hpos
        rw [saturating_sub_pred hpos]
        omega
      · -- not (w.retries_remaining > 0#u8) = true, so we escalate
        have ⟨t, ht, hn⟩ := bind_ok_inv hres
        simp only [Result.ok.injEq, Next.Wait.injEq] at hn
        subst hn
        simp only [measure]
        omega
    | Fail =>
      simp only [Result.ok.injEq, Next.Wait.injEq] at hres
      subst hres
      simp only [measure]
      have hnn : (0 : Nat) ≤ w.retries_remaining.val := Nat.zero_le _
      omega
  | atAwaitDeemed hres =>
    rename_i w res
    simp only [generated.machine_gen.machine.AtAwaitDeemed.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigAwaitDeemedResolutionResolution.resume] at hres
    cases res with
    | DeemedSuccess _ =>
      simp only [Result.ok.injEq, Next.Wait.injEq] at hres
      subst hres; simp [measure]
    | DeemedFailed =>
      simp only [Result.ok.injEq, Next.Wait.injEq] at hres
      subst hres; simp [measure]
    | DeadlineExpired =>
      simp only at hres
      have ⟨t, ht, hn⟩ := bind_ok_inv hres
      simp only [Result.ok.injEq, Next.Wait.injEq] at hn
      subst hn; simp [measure]
  | _ =>
    simp_all [measure]
    all_goals (first | case_bash | decide | omega)

theorem P4_terminates {cfg s evs t} (h : Reaches cfg s evs t) : evs.length ≤ measure s + 1 := by
  induction h with
  | done _ _ => simp
  | wait _ hs _ ih => have := wait_decreases hs; simp only [List.length_cons]; omega

/-! ## P2: the MPIN is collected at most once -/

def isCollectMpin : AnyEvent → Bool
  | .CollectMpin _ => true
  | _ => false

def mpinBudget : PayerPay → Nat
  | .AtInit _ => 1
  | .AtGetPaymentIntent _ => 1
  | .AtCollectMpin _ => 1
  | _ => 0

theorem mpin_budget_step {cfg s e s'} (he : event s = ok e) (hs : Steps cfg s (Next.Wait s')) :
    (if isCollectMpin e then 1 else 0) + mpinBudget s' ≤ mpinBudget s := by
  cases hs with
  | atEscalateToOps hres =>
    rename_i w r
    simp only [generated.machine_gen.machine.AtEscalateToOps.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigEscalateToOpsOpsDecision.resume] at hres
    simp [generated.machine_gen.machine.AtEscalateToOps.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigEscalateToOpsOpsDecision.event] at he
    subst he
    simp only [isCollectMpin]
    -- All outcomes of atEscalateToOps have mpinBudget = 0
    cases r with
    | Reverse =>
      have ⟨t, _, hn⟩ := bind_ok_inv hres
      simp only [Result.ok.injEq, Next.Wait.injEq] at hn
      subst hn; simp [mpinBudget]
    | Retry =>
      simp only [values.can_retry, bind_ok] at hres
      split_ifs at hres with hcond
      · simp only [values.decr_retry, bind_ok, Result.ok.injEq, Next.Wait.injEq] at hres
        subst hres; simp [mpinBudget]
      · have ⟨t, _, hn⟩ := bind_ok_inv hres
        simp only [Result.ok.injEq, Next.Wait.injEq] at hn
        subst hn; simp [mpinBudget]
    | Fail =>
      simp only [Result.ok.injEq, Next.Wait.injEq] at hres
      subst hres; simp [mpinBudget]
  | _ => simp_all [mpinBudget, isCollectMpin] <;> case_bash

theorem mpin_not_at_done {cfg s e t} (he : event s = ok e) (hs : Steps cfg s (Next.Done t)) :
    isCollectMpin e = false := by
  cases hs with
  | atEscalateToOps hres => exfalso; exact atEscalateToOps_no_done hres
  | _ => simp_all [isCollectMpin] <;> case_bash

theorem P2_mpin_at_most_once {cfg s evs t} (h : Reaches cfg s evs t) :
    (evs.filter isCollectMpin).length ≤ mpinBudget s := by
  induction h with
  | done he hs => have := mpin_not_at_done he hs; simp [List.filter, this]
  | wait he hs _ ih => have hb := mpin_budget_step he hs; simp only [List.filter_cons]; split <;> simp_all <;> omega

theorem P2_from_initial {cfg id s0 evs t}
    (h0 : initial id = ok s0) (h : Reaches cfg s0 evs t) :
    (evs.filter isCollectMpin).length ≤ 1 := by
  simp [generated.machine_gen.machine.initial] at h0
  have := P2_mpin_at_most_once h; subst h0; simpa [mpinBudget] using this

/-! ## P6: entity value properties -/

def idOf : PayerPay → TxnId
  | .AtInit w => w.id
  | .AtGetPaymentIntent w => w.txn.id
  | .AtShowError w => w.txn.id
  | .AtCollectMpin w => w.txn.id
  | .AtAwaitOtp w => w.txn.id
  | .AtAwaitApproval w => w.txn.id
  | .AtReqPay w => w.txn.id
  | .AtNotifyRejected w => w.txn.id
  | .AtAwaitCallback w => w.txn.id
  | .AtNotifySuccess w => w.txn.id
  | .AtNotifyFailed w => w.txn.id
  | .AtNotifyProcessing w => w.txn.id
  | .AtAwaitDeemed w => w.txn.id
  | .AtEscalateToOps w => w.txn.id
  | .AtNotifyConfirmed w => w.txn.id
  | .AtNotifyDeemedReversed w => w.txn.id
  | .AtNotifyReversalStart w => w.txn.id
  | .AtAwaitForcedReversal w => w.txn.id
  | .AtNotifyReversed w => w.txn.id

-- MAX_AMOUNT_PAISE is defined as 100000 * 100 = 10000000
-- Since this is a Result U64, we use the computed value directly
def MAX_AMOUNT_PAISE_VAL : U64 := 10000000#u64

def amountOk (a : Amount) : Prop := a ≠ 0#u64 ∧ ¬ (a > MAX_AMOUNT_PAISE_VAL)

def Inv : PayerPay → Prop
  | .AtInit _ => True
  | .AtGetPaymentIntent _ => True
  | .AtShowError _ => True
  | .AtCollectMpin w => amountOk w.txn.data.intent.amount
  | .AtAwaitOtp w => amountOk w.req.amount
  | .AtAwaitApproval w => amountOk w.req.amount
  | .AtReqPay w => amountOk w.req.amount
  | .AtNotifyRejected w => amountOk w.req.amount
  | .AtAwaitCallback w => amountOk w.txn.data.req.amount
  | .AtNotifySuccess w => amountOk w.txn.data.req.amount
  | .AtNotifyFailed w => amountOk w.txn.data.req.amount
  | .AtNotifyProcessing w => amountOk w.txn.data.req.amount
  | .AtAwaitDeemed w => amountOk w.txn.data.req.amount
  | .AtEscalateToOps w => amountOk w.txn.data.req.amount
  | .AtNotifyConfirmed w => amountOk w.txn.data.req.amount
  | .AtNotifyDeemedReversed w => amountOk w.txn.data.req.amount
  | .AtNotifyReversalStart w => amountOk w.txn.data.req.amount
  | .AtAwaitForcedReversal w => amountOk w.txn.data.req.amount
  | .AtNotifyReversed w => amountOk w.txn.data.req.amount

def doneAmount : Txn Terminal → Option Amount
  | ⟨_, .Success s⟩ => some s.req.amount
  | ⟨_, .Failed f⟩ => some f.req.amount
  | ⟨_, .Reversed r⟩ => some r.req.amount
  | ⟨_, .Abandoned _⟩ => none

theorem id_preserved_wait {cfg s s'} (hs : Steps cfg s (Next.Wait s')) : idOf s' = idOf s := by
  cases hs with
  | atEscalateToOps hres =>
    rename_i w r
    simp only [generated.machine_gen.machine.AtEscalateToOps.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigEscalateToOpsOpsDecision.resume] at hres
    cases r with
    | Reverse =>
      have ⟨t, ht, hn⟩ := bind_ok_inv hres
      simp only [Result.ok.injEq, Next.Wait.injEq] at hn
      subst hn
      simp [idOf, generated.entity.TxnDeemed.escalate_reversal] at ht ⊢
      subst ht; rfl
    | Retry =>
      simp only [values.can_retry, bind_ok] at hres
      split_ifs at hres with hcond
      · simp only [values.decr_retry, bind_ok, Result.ok.injEq, Next.Wait.injEq] at hres
        subst hres; simp [idOf]
      · have ⟨t, ht, hn⟩ := bind_ok_inv hres
        simp only [Result.ok.injEq, Next.Wait.injEq] at hn
        subst hn
        simp [idOf, generated.entity.TxnDeemed.escalate_reversal] at ht ⊢
        subst ht; rfl
    | Fail =>
      simp only [Result.ok.injEq, Next.Wait.injEq] at hres
      subst hres; simp [idOf]
  | _ =>
    simp_all [idOf]
    all_goals (first | rfl | (subst_vars; simp [idOf]) | case_bash)

theorem id_preserved_done {cfg s t} (hs : Steps cfg s (Next.Done t)) : t.id = idOf s := by
  cases hs with
  | atEscalateToOps hres => exfalso; exact atEscalateToOps_no_done hres
  | _ => simp_all [idOf] <;> case_bash

theorem P6a_id_preserved {cfg s evs t} (h : Reaches cfg s evs t) : t.id = idOf s := by
  induction h with
  | done _ hs => exact id_preserved_done hs
  | wait _ hs _ ih => rw [ih, id_preserved_wait hs]

theorem inv_wait {cfg s s'} (hi : Inv s) (hs : Steps cfg s (Next.Wait s')) : Inv s' := by
  cases hs with
  | atEscalateToOps hres =>
    rename_i w r
    simp only [generated.machine_gen.machine.AtEscalateToOps.Insts.Driver_frameworkMachineWaitPointPayerPayTxnTerminalFlowConfigEscalateToOpsOpsDecision.resume] at hres
    simp only [Inv, amountOk] at hi ⊢
    -- The result preserves the txn, so the amount is preserved
    cases r with
    | Reverse =>
      have ⟨t, ht, hn⟩ := bind_ok_inv hres
      simp only [Result.ok.injEq, Next.Wait.injEq] at hn
      subst hn
      simp [generated.entity.TxnDeemed.escalate_reversal] at ht
      subst ht; exact hi
    | Retry =>
      simp only [values.can_retry, bind_ok] at hres
      split_ifs at hres with hcond
      · simp only [values.decr_retry, bind_ok, Result.ok.injEq, Next.Wait.injEq] at hres
        subst hres; exact hi
      · have ⟨t, ht, hn⟩ := bind_ok_inv hres
        simp only [Result.ok.injEq, Next.Wait.injEq] at hn
        subst hn
        simp [generated.entity.TxnDeemed.escalate_reversal] at ht
        subst ht; exact hi
    | Fail =>
      simp only [Result.ok.injEq, Next.Wait.injEq] at hres
      subst hres; exact hi
  | _ => simp_all [Inv, amountOk, MAX_AMOUNT_PAISE_VAL] <;> case_bash

theorem inv_done {cfg s t a} (hi : Inv s) (hs : Steps cfg s (Next.Done t)) (ha : doneAmount t = some a) :
    amountOk a := by
  cases hs with
  | atEscalateToOps hres => exfalso; exact atEscalateToOps_no_done hres
  | _ =>
    simp_all [Inv, amountOk, doneAmount]
    all_goals (try (subst_vars; simp_all; done))
    all_goals case_bash

theorem P6b_amount_validated {cfg s evs t a} (hi : Inv s) (h : Reaches cfg s evs t) (ha : doneAmount t = some a) :
    amountOk a := by
  induction h with
  | done _ hs => exact inv_done hi hs ha
  | wait _ hs _ ih => exact ih (inv_wait hi hs) ha

theorem P6b_from_initial {cfg id s0 evs t a}
    (h0 : initial id = ok s0) (h : Reaches cfg s0 evs t) (ha : doneAmount t = some a) :
    a.val ≠ 0 ∧ a.val ≤ 10000000 := by
  simp [generated.machine_gen.machine.initial] at h0
  subst h0
  have := P6b_amount_validated (by simp [Inv]) h ha
  simp only [amountOk, MAX_AMOUNT_PAISE_VAL] at this
  obtain ⟨h1, h2⟩ := this
  constructor
  · intro hz; apply h1; scalar_tac
  · scalar_tac

end psp_flow
