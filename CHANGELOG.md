# Changelog

## 0.24.0

- Add opt-in runtime hooks for reservation lapse, preparation-bound admission snapshots,
  endpoint identity and retained fee ceilings.
- Let rails describe their server payment workflow and whether a policy wallet closes in
  one owner step. Existing providers retain their current interfaces and the new hooks
  default to refusing unsupported payment operations.
- `SettlementProvider::sequenced` lets a rail state that its settlements take no sequence number of the service's
  account. The default is `true`.
- `SettlementProvider::supported` takes the identity of the service's key, so that a rail can name the fee payer in
  its kinds. A rail that names none ignores it.
- Name the error codes `owner_request_refused` and `sending_changed`, beside `settlement_unresolved`. `ErrorCode` gains
  members, so an exhaustive map of it must add them.
