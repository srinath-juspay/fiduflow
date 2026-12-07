flow PayerPay for Txn -> Terminal {
    config: FlowConfig;

    events {
        ReqPay { req: PayRequest } -> u32;
        Notify { status: u32 } -> ();
    }

    wait_points {
        AtReqPay @ Authenticated
            event: ReqPay { req: self.req }
            resume(resp) {
                match resp {
                    x => -> AtNotify
                }
            };

        AtNotify @ Authenticated
            event: Notify { status: 42 }
            resume(_ack) {
                Done(txn.terminal())
            };
    }
}
