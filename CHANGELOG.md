# Changelog

## 0.23.1

- Add opt-in runtime hooks for reservation lapse, preparation-bound admission snapshots,
  endpoint identity and retained fee ceilings.
- Let rails describe their server payment workflow and whether a policy wallet closes in
  one owner step. Existing providers retain their current interfaces and the new hooks
  default to refusing unsupported payment operations.
