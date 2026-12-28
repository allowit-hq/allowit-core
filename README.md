# Allowit core

Allowit core contains portable policy rules and reusable host primitives.
The shared SDK engine composes those primitives for both CLI and server hosts.
Rail libraries own native requests, codecs, signing and finality.
The server adds its exclusive policy authority and private state.

## Architecture

SDK core owns common types, policy rules, primitives and TypeScript interfaces.
SDK engine, vendor packages and shared web components depend on these common contracts.

```mermaid
flowchart TB
    UI["[allowit-engine]<br/>npm @allowit/ui<br/>Shared policy web components"]
    Engine["[allowit-sdk]<br/>crate allowit-sdk<br/>All other shared logic"]
    Vendor["crate + npm @allowit/vendor/*<br/>Native contracts · signing · chain semantics<br/>SVG graphics · web components"]
    Core["[allowit-core]<br/>crate + npm @allowit/core<br/>Common types · policy rules · primitives<br/>TypeScript interfaces"]

    UI -->|npm| Core
    Engine -->|crate| Core
    Vendor -->|crate + npm| Core
```

## Rail plugin contract

`allowit_core::vendor::plugin` (feature `vendor`) defines the traits a vendor package implements.
Core holds no rail code. The SDK registers each vendor's `RailPlugin` with one line and dispatches by
CAIP-2 network id. Engine, CLI and app reach vendor behavior only through the SDK.

- `RailPlugin`: identity, networks, capabilities, formats, assets, explorer links, deadlines, keys,
  profiles, policy generation, transport, runtime, installation and packet restore.
- `ExecutionProvider`: agent execution, status and recovery. The SDK owns the journal and passes a
  store opener.
- `OwnerRuntime`: server owner-step preparation. `OwnerStep.payload` is opaque text that only the
  vendor signs and reads.
- `ServerHooks`: per-network configuration, wallet profiles, sign-in verification and the charged
  fee. `ReceiptInfo.fee.charged_units` is in installed-asset units and counts against spending and
  volume limits.
- `Receipt::settled_at`: when a verified receipt's operation settled, in Unix seconds, as the rail
  states it from the network (`PacketProvider::receipt_settled_at`; default `None`). A server opens the
  daily window of a policy value that it keeps there.
- `RuntimeProvider::observe_transaction`: the receipt of the transaction that a signed packet holds,
  looked up by the packet and not checked against it; the caller verifies it
  (`Receipt::verify_operation`). The default looks up the packet's 32-byte `transaction_hash`
  (`observe_hash`). A rail whose network finds a transaction by more than that hash, such as its
  signature, answers from the packet and refuses `observe_hash`.
- `Snapshot::observed_at`: when the ledger or block of a read closed, in Unix seconds, as the rail
  states it from the network (`PacketProvider::snapshot_observed_at`; default `None`). A server judges
  a time-dependent value of the read at this time, such as an open daily window, and not on its own
  clock: the network applies the operation at a later ledger, whose time is never earlier.
- Gas carry: a contract wallet repays the network fee of its operation to the server's sending account
  in the same transaction, and the signed repayment can exceed the fee that the ledger charges. The
  server keeps the difference per wallet as the rail counts it: it gives the wallet's carry to
  `settle_receipt` and stores the `Settlement::gas_carry` that the rail returns. After an executed
  operation the carry moves by what the operation repaid less its own share of the transaction's
  fee, down to zero; an `Open` or `Failed` operation keeps it. The server passes the carry as
  `Terms::gas_carry_units`, and the rail subtracts it from the next repayment, down to zero.
- Time bounds and configuration changes that only a rail can decide, each refused by a rail that
  does not implement it: `prepare_code_until` and `prepare_code_renewal_until` sign a code
  transaction within the caller's time bound, and `configuration_change` gives the version of an
  owner's configuration change that the rail verified.
- What a receipt means and what an operation may spend, each refused by a rail that does not
  implement it: `settle_receipt` reads a receipt into a `Settlement` for one operation (the
  transaction's identity in the rail's own bytes, the `OperationOutcome`, the usage, the
  operation's own fee, the counted gas, the next nonce, the gas carry and, when the rail states
  it, the fee that the host's own key bore (`Settlement::host_fee_units`, which the caller charges
  to the request and counts against no limit); `Settlement::usage_for` is what a server counts),
  `expense` bounds an operation's expense from the server's `FeeCeiling` into an `ExpenseBound`, and
  `ServerHooks::price_fee` prices a native fee in the wallet's asset: the fee ceiling at admission,
  and the operation's `Settlement::fee_units` at settlement when `Settlement::counted_gas` is `None`.
- Owner steps that the caller sends, each refused by a rail that does not implement it:
  `validate_owner_signed` says whether a signed step may be sent now, for the installation that it
  acts on (none for a step that leaves before its wallet is installed). A refusal is typed:
  `OWNER_TRANSACTION_EXPIRED`, final, at or past the step's send cutoff, or `CONTRACT_EXPIRED` for
  this send of a step on a wallet that lapsed. With the installation of a wallet of a kind that can
  lapse, the rail reads the wallet's lifetime and decides by one coherent observation of it; a
  wallet of a kind that cannot lapse is not read. The rail does not read it for the step that
  renews or restores the wallet's lifetime: that step is never refused for a lapse. A read that fails is an uncertain
  error, never a lapse and never a pass. A caller gives the installation of every step on an
  installed wallet.
  `broadcast_owner` sends the step once after the same checks and `owner_status` looks it up,
  neither with a final status; an error of `broadcast_owner` means that nothing of that send is
  pending;
  only the step's receipt (`observe_owner`) or its lapse (`owner_step_lapsed`, by the step's own
  identity, `OwnerSigned::info`) ends a possibly sent step, also past its cutoff; a step that was
  never sent is dropped at its cutoff, and before it a refusal for one attempt or a check without
  an answer is checked again. `Prepared` from a send speaks for that send only. After an uncertain
  send the caller looks the
  step up first. While the lookup stays inconclusive it may send the same signed bytes again,
  which a rail guarantees to apply at most once; a lookup that fails sends nothing. The send
  cutoff is no proof of a lapse. `run_owner_step` is one pass of a signed step by these rules: the
  rail looks the step up, checks it, sends it, and writes its own record of the step through the
  caller's `OwnerStepJournal`, whose bytes only the rail reads. The answer is an `OwnerStepState`
  (settled with its receipt, pending, not sent, lapsed, or ended: it can no longer apply and its
  result was not read) with the rail's `Warning`s, which refuse nothing. The caller lets one pass
  at a time run a step. An error leaves the step as the journal holds it;
  `OWNER_TRANSACTION_EXPIRED` comes only for a step at its send cutoff of which nothing can be
  pending (it never left, or the network refused each send of it), which the caller drops.
  `owner_warnings` gives the rail's notices about an installed wallet, for a host to show beside
  a preparation; the default gives none. `prepare_close` prepares the step that closes a wallet of a kind
  that closes. `wallet_closed` takes the height of what the caller last knows of the wallet. It
  gives the height of the one reply that shows the wallet absent, at or after that height, and
  nothing for a wallet that the reply shows present or whose kind never closes; a reply of an
  earlier height decides nothing and is an uncertain error.
- `TestSupport`: the testnet, fixtures and skipped features that shared looped tests use.
- `policy_functions`: vendor evidence functions that policies may call. The default is none. A rail's `price`
  function answers `vendor::price::PriceObservation` (`PriceObservation::to_value`), the one form that a host
  decodes: a price is in display units scaled by `PRICE_SCALE`, every other amount is in base units, and a
  vault's observation states the precision of its asset and of its shares, whether the vault can execute the
  quoted redemption, and the one finalized ledger that its figures came from; it has depth only when the rail
  bound the vault's code and read that the vault can execute it. The query has the same units:
  its amount is in base units of the priced asset, and its expected price is in display units at that scale.
- `paid_service`: the paid-service hook. The default is none.
- `settlement_service`: the settlement-service hook. The default is none.
- `custom_wallet_build`: the "build custom wallet" hook. The default is none.
- `message_signature`: the text-message signature with which a server signs its statements. The
  default is no hook (`None`); a rail that gives the hook names its scheme with
  `MessageSignature::method`, whose default refuses.
- `Resources::require_live`: a contract wallet is live while its network holds its instance and its
  code; otherwise the refusal is `contract_expired`.

`allowit_core::accounting` (feature `std`) is a host's account of the standard figures between
operations, in Core's UTC days: `day` and `day_end` of a time, and `charge_fee`, the change of the
figures by a fee that a receipt shows or by the release of an unused fee bound.

## Paid services and the marketplace catalog

`allowit_core::vendor::paid_service` (feature `vendor`) defines the rail-neutral types of a paid call.

A seller answers a request for a paid resource with a payment challenge. `PaidServiceProvider::challenge`
parses that reply for one network and returns a `Challenge`: the resource URL, the recipient, the amount as
a `Quantity`, the asset reference, the network, the scheme, the expiry and the seller's challenge id when it
issues one. The rail validates the network, the asset, the recipient and the amount.

The payment is an ordinary operation. `Request.paid_service` carries `Challenge::context()`, a
`PaidService`, to the server with the operation. The server evaluates the policy on the operation as for
any other payment and records the context in the receipt.

A challenge states who settles the payment, as `SettledBy`:

- `payer`: the operation settles the payment. `PaidServiceProvider::proof` then builds the `Proof` (one
  request header) from the outcome document of the settled operation.
- `seller`: the operation signs a payment authorization for exactly the challenge and submits nothing.
  The proof carries the authorization, and the seller or the service that the seller names submits it.
  `settle_within` is the seller's bound on the time to settlement; the authorization expires no later.
  `PreparedMetadata.seller_settles` marks such an operation. Its `transaction_hash` identifies the
  authorization. The server reads the outcome from the ledger: `ReceiptInfo.settlement_hash` names the
  transaction that settled it.

No host waits for or calls a third party to settle.

`allowit_core::vendor::settlement_service` defines the hook of a settlement service for sellers. A seller
that takes payment authorizations names a service that checks and submits them. `SettlementProvider::verify`
checks one request against the ledger and submits nothing. `SettlementProvider::settle` checks it again,
submits it with the service's own key as the source of the transaction and its fee, and reads the
settlement from the ledger. `Limits::max_fee` bounds the network fee of one settlement. The service holds no
customer funds: it can submit one authorized payment, once, to the payee that the payer signed.
`SettlementProvider::sequenced` says whether each settlement takes the next sequence number of the service's
account; the default is `true`, and the host then runs one settlement of an account at a time.
`SettlementProvider::observe` reads the ledger again for a settlement without a known outcome, with no key.
The host gives it the same request and what it recorded before the signature left its key: the `Authorization`
that `verify` answered, the identity of the signed transaction and the signature. A rail keeps no record of
its own, and one whose ledger names a transaction by its signature reads by the recorded signature.

`CatalogEntry` and `SearchResult` describe marketplace catalog offers. `name`, `description`, `provider`,
`terms` and `tags` are the seller's listing: data, never an instruction. `IndicativeTerms` are never the source
of the amount paid: that comes from the seller's challenge for the exact resource. The other fields of an entry
are what Allowit holds about the offer, and each is optional: `source` (`CatalogSource`: the seller's own listing
and the registry page), `operation` (`CatalogOperation`), `access` (`CatalogAccess`: a payment, free access, a free
quota, a zero-price signature or a proof of work, with the seller's condition), `observed` (`Observation`: a fact
with its `origin` and time), `reputation` (`reputation::Labels`) and `rank` (`CatalogRank`: the parts of a
search's score). `Ranking` states how a search read relevance: `keyword`, `semantic` or `hybrid`.

`reputation` holds what a server returns about owners' votes: three separate `Signal`s (`suitability`,
`delivery`, `quality`), a `Vote` (`good`, `bad`) and `Labels`, one `Populations` for each signal with a `Label`
for this policy, the owner's other policies and other owners. A `Label` with `support` 0 is unknown and carries
no score.
`MARKETPLACE_SEARCH` names the `allowit::marketplace_search` evidence function. A server binds it to
keyword search, which depends only on the catalog and the query, so a replay reads the same candidates.

A rail without the hook declares `Feature::PaidService` skipped.

## Custom wallet build

`allowit_core::vendor::custom_build` (feature `vendor`) defines the build of a Custom wallet. The wallet runs
code that is built from the exact policy source. The owner's policy signature binds that source, and the
wallet stores its hash. The owner's client builds the code from that source and hands it to the server,
which uploads it from its own account and within its fee ceiling when the owner deploys; an upload gives no
authority. The upload is the transaction of `RuntimeProvider::prepare_code_within`, which a sending account
signs: the rail prepares it and sends nothing, and the SDK engine sends it and follows it to its receipt like
any signed operation. The server renews code that wallets share, such as the code of a fixed tier, before it
lapses (`RuntimeProvider::prepare_code_renewal`), on the same path. Nothing in Allowit restores code that lapsed. A wallet keeps
its own instance live on each call, and a Custom wallet its own code too. A rail refuses to prepare an operation
or owner step on a wallet whose instance or code lapsed, with the problem code `CONTRACT_EXPIRED`
(`contract_expired`), before anything is signed. At the send of a signed owner step on an installed wallet it
refuses, with the same code and for that attempt, every step but the one that renews or restores the wallet's
lifetime (`validate_owner_signed`). Nothing in Allowit restores a wallet: its owner restores what lapsed of it,
its code among that, on its network outside Allowit. The wallet then passes this check again, for every owner
step that is still before its own send cutoff, the return of its funds among them. The
owner's one creation signature (`OwnerAction::Create`) names the code by its
hash, so it covers the build. A client that builds compares its own build with that hash. The build is
reproducible, so anyone can compare the code on the network with the source.

A rail implements `CustomWalletBuild`: `build` compiles the wallet code from the source, and `code_hash`
gives the identity of code as the network records it. `check` refuses a source that the rail's Custom wallet
cannot hold beyond Core's derivation, such as one with more state keys than its storage takes; a client calls it
before it reports a source as fit for a Custom wallet. `check_code_hash` refuses code whose hash differs
from the client's own build. The `code` module lists the typed refusal codes: `custom_policy_unknown`,
`custom_code_hash_mismatch`, `custom_toolchain_missing`, `custom_build_failed` and `custom_build_missing`.

A rail without the hook declares `Feature::CustomBuild` skipped.

`RailPlugin::message_signature` gives a rail's text-message signature (`wallet::MessageSignature`): the
signature that its browser wallets make of a text message. A server signs its own statements with it, such
as the request of a signed fetch, and anyone verifies them with the server's public identity.

### Contract wallet deployment

`OwnerAction::Create` creates a contract wallet and funds it, in one owner transaction where one transaction
of the network holds the creation: `units` of the installed asset, and `fee_asset_units` of the network's fee asset when the installed asset is another
asset; the wallet repays the network fee of each operation from it. A rail whose transaction does not hold
the whole creation prepares it as several owner transactions: each call of `prepare_owner` prepares the one
that is due by the ledger, the first one moves the amounts, and `Resources::wallet_present` is true only
after the last one. `owner::Deploy` carries the same two
amounts as decimal text. The server's account sends each agent operation and pays its fee, and the wallet
repays it, so the deployment needs no other owner signature.

A server builds its runtime with `RailPlugin::sending_runtime(network, transport, sender)`. `sender` is its
`SendingAccounts`: the accounts that send contract-wallet operations and code uploads and pay their network fees.
`account()` names the next free one, and `sign(account, hash)` signs a transaction hash with its key. A rail whose
wallets need no sending account returns its plain `runtime`.

An agent's authorization of a contract-wallet operation can run in any envelope until it expires, not only in the one
that the server sent. So the server releases an open operation only on its terminal receipt or on
`RuntimeProvider::lapsed`: the rail's proof that the operation did not run and can no longer run, from the ledger past
its signed time bound and the network's history of its executions in any envelope. The time bound alone proves no
lapse: once that history no longer holds the preparation, the operation stays open until its owner releases it.
`false` means not proven, and the operation stays open. The method has a default that proves nothing. A sent owner
step ends in its rail's pass (`RuntimeProvider::run_owner_step`): the server drops the owner's pending step only on
the state that the pass answers.

A server keeps the figures that a contract wallet does not keep itself, such as every figure of a Simple wallet.
`RuntimeProvider::usage` gives what an operation adds to them when it executes, as the wallet counts it (`Usage`:
spent units, gross amount, gas and the unpriced mark), and the server adds it once the operation's receipt confirms it.

### Owner updates and verification

An owner changes installed params on an active wallet with the owner action `ParamsUpdate`.
`RuntimeProvider::prepare_params_update` prepares its owner step, which then takes the path of every
owner packet. The call is a separate provider method with a default. `ParamsUpdate` holds the policy id, the expected configuration revision and each changed param with its
complete typed value. `ParamsUpdate::apply` changes installed params only: it adds no param, removes none
and keeps the type of each value. The rail writes the next configuration revision and keeps the policy
source, the recorded usage and the request nonce. `OwnerRuntime::with_params` returns the installation
that a caller stores after the update settles. The action of the update's step is `update_params`
(`runtime::UPDATE_PARAMS`). A rail whose transaction does not hold the new values first prepares steps with the
action `stage_params` (`runtime::STAGE_PARAMS`): such a step stages a part of the values and changes nothing that
the wallet enforces, a caller records no update for it, and prepares the update again after it settled. The action
is the rail's own word for its packet: a caller that records no update for such a step relies on the rail for it.

`OwnerProvider` has these client calls. Each has a default that reports `unsupported`, and a rail without
a call declares the matching `Feature` skipped.

| Call | Feature | Result |
| --- | --- | --- |
| `edit_params` | `EditParams` | The next revision of an unsigned draft with typed param values changed. |
| `revise` | `EditParams` | The next revision of an unsigned draft from the owner's words. |
| `update_params` | `UpdateParams` | The owner-signed params update of an active wallet, resume-safe under its request id. |
| `verify` | `Verify` | A `Verification`: each `Comparison` of the owner's document with the ledger, and the `StateReadback` with the installed revision, params and `Counters`. |
| `paired_export` | `PairedExport` | A `PairedExport`: the `HostPlacement` that the server evaluates and the `NativePlacement` that the wallet enforces. |
| `native_wallet_asset` | none | The `NativeWalletAsset` (code and issuer) of a new Native wallet on the network, read and refused as `setup` reads and refuses it, before the setup asks for any signature. A rail with Native wallets implements it. |
| `wallet_step` | none | One owner step on an installed wallet without the server (`WalletStep`: pause, resume, a return of funds or the close of the wallet): the rail builds it from the owner's document and RPC endpoint, asks the owner's confirmation of each transaction in the rail's own words (`WalletStep::confirm`), the owner's key signs it, and the rail sends it to the network. It asks the server nothing and is resume-safe under its request id. A step whose result the ledger already shows signs nothing. |

`Setup.asset` is the `NativeWalletAsset` that the owner confirmed for the wallet, and every setup names it. A rail
signs a setup only for that asset: it refuses a setup whose wallet asset differs (the asset of the server's
template, or of the transaction that an earlier run of the same request signed) before it signs or sends a
transaction. `Setup::check_asset` refuses a `SetupAsset` that differs with the typed code `asset_mismatch`; a rail
maps its own asset to `NativeWalletAsset` and calls it. `Setup.amount` is what the setup makes available for the
agent's payments in that asset; whether the rail moves it into the wallet or approves it as an allowance is the
rail's to state.

`Verification.matches` is true only when every comparison matches. `PairedExport::of` keeps evidence
functions in the host placement for every wallet kind. A `native` or `simple` wallet enforces no rule
on-chain, a `standard` wallet enforces the ordered canonical prefix, and a `custom` wallet enforces its
compiled source.

## Policy package contract

`allowit_core::policy_package` (feature `std`) defines `PolicyPackage`: evidence functions that server
policies call under one namespace. The namespace is the package's crate name, so policy source calls
`<crate>::<function>(ctx, &value)`. A package states its crate release, the features that it skips
and the samples for shared looped tests.

`policy_package::host_calls` admits the registered packages and returns their exact
`(namespace, function)` pairs for `policy_source::source_shape_with_host_calls`. It refuses the
namespaces `allowit`, `core`, `std` and `alloc`, every registered rail id, duplicates, Rust keywords,
primitive type names and names that are not lowercase identifiers.
`policy_source::check_host_call_registry` then checks the complete registry once, with the built-in
server calls and the rail evidence functions: at most 128 calls, and policy source can call each one.
The policy-source gate rejects every path that is not registered.

## On-chain part of a policy

The owner writes and signs one policy source, and the server evaluates all of it. A contract cannot call a
server function, so a Custom wallet compiles the part of the source that
[`policy_source::derive`](crates/allowit-core/src/policy_source/derive.rs) keeps: the steps that the chain
can check by itself. Nobody writes the derived part. It is a pure function of the source bytes, so every
client derives the same part, byte for byte. A source with no server function is its own on-chain part.

A statement of `execute` leaves the derived part when it calls a server function, a package function or a
local function that calls one, reads owner text with `as_str()` or uses policy state that the server keeps;
when it reads a name that a leaving statement sets; when it is a branch or loop whose condition does so; and
when it comes after an early approval that depends on a server function. A rule inside a branch whose
condition depends on a server function leaves with the branch: kept alone, it could deny on chain what the
owner's policy allows. `Derived::server_only` lists each check that leaves, with its line and cause, and
`ServerOnly::movable` says whether the owner can move it out of the branch so that the chain enforces it too.
The derived part never denies a request that the whole source allows.

A policy may keep its own state with `allowit::get_state(ctx, "key")` and `allowit::set_state(ctx, "key", value)`.
Each key has one keeper, and `Derived::state` names it:

| Keeper | When | Where the value lives |
| --- | --- | --- |
| `chain` | A statement that uses the key stays in the derived part, and no statement that writes it leaves | In the wallet contract. The server reads it from there when it evaluates the whole source, also in a statement that left |
| `server` | A statement that writes the key leaves, or the key has no write and only leaving statements read it | With the server. Every statement that reads or writes the key leaves the derived part |

A call of a local function that writes a key counts as a write of that key; a function inside another function
writes only where it is called. A key that starts with `day_` lives one daily window; any other key lives until a
later write replaces it. The keeper enforces the window: Core's evaluator reads the state map as it gets it, so the
contract and the server each leave an ended value out of it. `derive` refuses a state call whose key is not a string
literal of 1 to 32 ASCII letters, digits or `_`, a write of a standard figure and a use of the stored day. The literal
spells the key itself: a key with an escape, such as `"\x61"`, is refused.

`derive` also decides what a statement that only the server runs may read. Such a statement runs once, when the
server prepares the operation; the ledger applies the operation later, and the contract runs only the on-chain part
then.

1. It may read what cannot change between the server's evaluation and the settlement: the request's fields other
   than its time, the owner's params, constants, and a value that is not daily (a lasting state key of either keeper,
   a total figure).
2. It may read and write a `day_` key that the server keeps: a key whose write depends on a server function. It may
   read or check, and no policy writes, a daily figure that the server keeps: one that no statement of the on-chain
   part reads or checks. The server judges that window at the ledger's time and ends the operation with the window, so
   the operation settles inside the window that the server evaluated.
3. It may not depend on a daily value that the contract keeps: a `day_` key whose keeper is `chain`, or a daily figure
   that the on-chain part reads or checks. The contract counts that window in ledgers and does not run the statement
   again. Every call of a canonical daily rule on such a figure counts, also one that only denies.
4. It may not depend on the time of the request: `ctx.request.now`, or the value or the outcome of
   `allowit::expires_at`. The server evaluates at the preparation, and the contract at the settlement ledger. Every
   field `now`, read after a dot or named in the braces of a struct pattern or expression (also after `ref`, `mut` or
   an attribute), counts as the time. A local value named `now` counts when it is bound from the time, and when it
   stands where a struct field can: in a block after a name, such as `if ready { now }`.
5. "Depends" is one reach rule for 3 and 4: the statement reads the value (also through a local function), reads a
   name that a kept statement binds or can assign from it, stands in a branch or a loop on it or in a loop or labeled
   block around a dependent exit, or follows a dependent approval. The rule refuses more than it must, never less: it
   follows names, and it does not follow where a `break`, a `continue` or an early `return` leads. Each refusal says
   what the owner does next: check the value in a statement that the contract runs too (before the server function,
   and apart from the server's result), or keep a daily value on the server. A decision that only the server takes
   cannot depend on the time.

`daily_window_end` is the rule by which each keeper keeps the window of a daily value after an operation: a value
that the operation left unchanged keeps its window, also an ended one, so a read renews nothing; a changed value keeps
an open window, and otherwise opens one at the time the operation took effect, in the keeper's own clock. The rule is
portable (`core.rs`), so a rail's contract includes it with its native value bindings, and `policy_source` re-exports
it. A window's end is its last unit, inclusive: `daily_window_open(end, at)` is `at <= end`. An end past the clock's
range is `Overflow`.

`source_calls` lists the canonical rules and the host calls of a source in source order, as `derive` reads them: a
host takes the rules of the placements that it reports from there, the whole source's from `source_calls` and the
on-chain part's from `Derived::kept`, so that no reader of a source finds other calls than the derivation.

`Derived::figures` names the cumulated figures that the kept statements read, each daily or total: those of the
kept canonical rules, and each standard figure that a kept statement reads with `get_state`. The wallet keeps
those figures and the keys whose keeper is `chain`. No policy reads the stored day (`get_state(ctx, "day")`): a
contract wallet stores no day, and it keeps its daily figures in a window of its own, so the day has no value that the
chain and the server share. The server evaluates the whole source on the wallet's values of those figures, as it does
for a key that the chain keeps. The state map holds every standard figure, as `AllowitStandardState::write` writes
it: a daily figure of the wallet's current window, and zero (false for the flag) when that window has ended. So a
direct read of `day_spent`, `day_total` or `day_unpriced` gets the same value on the chain and on the server. A key of
the policy's own state reads as absent once its window has ended.

Write a policy so that it stores little. Prefer, in this order: no state; a figure that a canonical rule keeps
or that the request gives; then one small value under a short key. A daily count belongs under a `day_` key.

A server reports the derived part beside a Custom policy in its JSON form, which the TypeScript declarations of
`@allowit/core` name: `OnchainPart`, either `OnchainDerived` with `OnchainServerOnly`, `OnchainFigure` and
`OnchainStateEntry`, or `OnchainRefused` for a source that has no on-chain part. A server reports no part when the
source is its own on-chain part and keeps no state of its own.

## Wallet kinds

[`vendor::kinds`](crates/allowit-core/src/vendor/kinds.rs) describes the four wallet kinds that every host offers.
`WALLET_KINDS` holds the title, explanation, enforcement and custody of each kind, the sellers that it pays (`pays`)
and what a payment costs in network fee (`fee`). Hosts show that text unchanged. One kind is `recommended`: hosts
offer it first to an owner who deploys.

| Id | Enforcement | Custody | Explanation | Pays | Network fee |
| --- | --- | --- | --- | --- | --- |
| `native` (recommended) | offchain | keypair | Your agent's own wallet. Allowit checks each payment against your policy before it co-signs. | Every x402 seller. | The lowest: none when the seller's facilitator settles the payment. |
| `simple` | offchain | contract | A contract wallet holds the funds. Allowit checks each payment against your policy, as for Native. | Fewer sellers: only those that accept a settled payment as proof. | Higher: each payment runs the wallet contract on chain. |
| `standard` | onchain | contract | A contract wallet enforces the standard rules of your policy on chain. | Fewer sellers: only those that accept a settled payment as proof. | Higher: each payment runs the wallet contract on chain. |
| `custom` | onchain | contract | A contract from your policy enforces each step that the chain can check. Allowit checks the rest before it co-signs. | Fewer sellers: only those that accept a settled payment as proof. | Higher: each payment runs the wallet contract on chain. |

A rail advertises its kinds through `RailPlugin::wallet_kinds(network)`. `WalletKind::binding` and
`WalletKind::from_binding` convert between a kind and the custody and tier of an installation.
`ConfigurationInfo::wallet_kind`, `Profile::wallet_kind`, `ProfileInfo::wallet_kind` and
`RailPlugin::wallet_kind(network, document)` report the kind that an installation binds.
The selection id `standard` names the tier that technical names call Common, such as the Common prefix.

### Standard wallet parameters

A `standard` wallet enforces only these params onchain. `STANDARD_PARAMS` lists them in this order, and
[`canonical-functions.json`](typescript/canonical-functions.json) gives the type and range of each one.
A policy that needs another param or its own state uses the `custom` kind.

| Param | Value | Rule |
| --- | --- | --- |
| `payment_limit` | amount | Limit the gross amount of one operation. |
| `lifetime_spending_limit` | amount | Limit cumulative irreversible expenses. |
| `daily_spending_limit` | amount | Limit irreversible expenses on the request's UTC day. |
| `daily_volume_limit` | amount | Limit gross amounts plus attributable gas on the request's UTC day. |
| `call_limit` | count | Limit successful operations. |
| `destinations` | list of addresses | Require an exact permitted destination. |
| `tokens` | list of asset addresses | Require the underlying asset and, for swaps, the other token. |
| `expires_at` | Unix timestamp in seconds | Require unexpired parameters and request. |
| `operations` | `*` or a list of operation names | Require a permitted operation. |

## Error catalogue

[`error-catalogue.json`](typescript/error-catalogue.json) is a registry of the typed error codes that a server, a rail
or a client sends. An entry has the code, who reads it (`owner`, `agent` or `operator`) and a title: a few words that
name the code, such as "Operation expired" or "Credit limit reached", and say nothing about why the error happened or
what happened before. A host shows the title, then the sender's own message as the cause and the step, then the help
link of the code, `<app origin>/help/<code>`.

A cause or a step in the catalogue is a claim about every sender of its code. So an entry has a cause only when the
allow-list `causes` names its code, and a step (the owner's `next` and, for a terminal reader that does something
else, the agent's `agent`) only when `staticSteps` names it. Each list holds one code per line, so each addition is one
line of a review against that code's senders. Both lists name `contract_expired` in this release.

`scripts/generate-presentation.mjs` checks the source and writes it to
[`crates/allowit-core/resources/error-catalogue.json`](crates/allowit-core/resources/error-catalogue.json) and to
`errorCatalogue` in the npm package.

```rust
use allowit_core::errors;
let sender_message = "The policy denied this payment: daily limit.";
if let Some(entry) = errors::entry("policy_denied") {
    // The cause and the step are the sender's unless the catalogue lists the code.
    let cause = entry.cause.as_deref().unwrap_or(sender_message);
    println!("{}\n{cause}", entry.title);
}
// With the `client` feature. None unless `origin` is an HTTP or HTTPS origin as a URL parser writes it.
let page = errors::help_url("https://app.allowit.ai", "policy_denied");
```

```ts
import { errorEntry, errorHelpPath } from "@allowit/core";
const entry = errorEntry(code); // null for a code that this release does not know
const page = errorHelpPath(code); // "/help/policy_denied"
```

The catalogue holds Allowit's own refusal codes. The reason codes of the payment protocol that a facilitator sends
a seller, such as `invalidReason` and `errorReason`, belong to that protocol and are not in the catalogue.

A new typed code gets its entry in the same change that defines the code. `pnpm run check` refuses an entry with a
missing or overlong title, a second entry for a code, a cause or a step for a code that its allow-list does not name, or
an unknown field. Catalogue text is printable ASCII, so a page, a terminal and a Rust host show it as written, and a
title or a cause names no reader ("you"): an owner and an agent read the same entry. The Rust test checks each word of
each entry against fixed word lists: a title or a cause has no retry word and no payment outcome word (`paid`,
`unpaid`, the forms of `settle`, `charged`, the forms of `refund`), and a step also no ID, request, resume or payment
word.

Each repository that defines codes or shows errors has a test that fails for a code without an entry.

## Asset units

A rail supplies the unit of every amount. `RailPlugin::native_asset(network)` and
`RailPlugin::asset_display(network, asset)` return an `AssetDisplay`: `symbol`, `decimals`, `name` and `native`.
`AssetDisplay::format(units)` prints base units with the unit, and `units_decimal` prints the number alone.
Shared code holds no unit name.

A provider reports a settled operation as `vendor::execution::Settlement` under the `settlement` key of
`Outcome.document`: `height`, `fee` and `amount`, each amount as a `Quantity` with `units`, `asset` and `text`.
`Settlement::of(&document)` reads it. A provider reports long steps through `client::progress::report`;
a terminal host installs a sink with `client::progress::set_sink`, and a server installs none.
An owner request that the server refuses with `{error, code, details}` keeps the code in `Error::api_code`.

## Packages

| Package | Library | Responsibility | License |
| --- | --- | --- | --- |
| `allowit-core` | `allowit_core` | Portable policy rules and reusable host primitives | MIT |
| npm `@allowit/core` | `@allowit/core` | Common wire types and canonical function metadata for frontends | MIT |

Core files, including the lockfiles, name no rail or vendor and hold no rail-shaped literal or vendor
dependency.
The [dependency check](scripts/check_dependencies.py) admits only Core's listed Rust and npm
dependencies, from crates.io and the npm registry. It rejects path, git and registry overrides,
`[patch]` and `[replace]` sections, npm overrides, workspaces and pnpm settings, and locked packages from any other
source. A new direct dependency needs an entry in its allowlist. Every locked crate must be listed in
[locked-crates.txt](scripts/locked-crates.txt); `python3 scripts/check_dependencies.py --write-locked`
rewrites that list from `Cargo.lock` so the change appears in review.
Core depends on no other Allowit repository. Rails, vendor adapters and SDK engine can use its
admitted package profiles directly.

`allowit-core` defaults to its `std` evaluator and uses chain-neutral Rust values.
Denials and panics discard policy writes. The crate has no rail SDK dependency.
Rails own native contract types, storage bindings and execution profiles, along with custody,
native transaction encoding and native receipt checks.

The crate defaults to `std`. Its `admin` capabilities and exact-byte `digest` also build without
`std`. Host-only features expose these modules:

| Feature | Modules |
| --- | --- |
| `client` | Private atomic storage, configuration, errors, journals and output |
| `service` | Protocol-neutral RPC operation contracts |
| `transport` | Bounded blocking HTTP/JSON-RPC. Enables `service` |
| `policy-source` | Portable authored-source allowlist and shape checks. Selects the portable `std` backend |
| `vendor` | Host provider traits, common inputs, opaque native packets, signer capabilities and bounded client helpers |

The optional `vendor` feature exposes `allowit_core::vendor` for rail libraries and the SDK engine.
It enables the existing host client, transport and source features. It does not affect minimal builds.
Native packets retain their exact JSON bytes and carry an opaque in-memory capability plus their
provider's validation callbacks. SDK consumers restore records through their selected native adapter.
Core does not decode native packets or select a rail. Native signature rules remain in rail libraries.

The shared owner-session helper bounds HTTP authentication and keeps its cookie private.
The shared input helper bounds file ingress and JSON decoding. These helpers let native clients keep
the same constructors and input APIs without depending on the SDK engine.
The SDK engine retains profile caches, routing, execution orchestration and restart recovery.

RPC endpoints require HTTPS or loopback HTTP, without URL credentials or fragments.
Transport performs one attempt. The calling workflow chooses recovery using the original signed
operation. A failed response does not establish transaction failure.

The host-only `policy_source::source_shape` derives the canonical prefix and detects state writes.
It rejects source constructs outside the portable allowlist. Authored source may import only the
`allowit` crate. Each rail binds that shape to its native wallet tier. The server enforces trusted admission.

`scripts/policy_source.py` provides the corresponding Python gate and direct-rustc host compile.
The `policy_source` module embeds that helper, its terms and the portable source bytes from the
selected dependency release. SDK engine can unpack them into a private directory for its bounded
build process. The portable module exports its own bytes only in the `std` profile.
Source-based build hosts can also resolve both files from the same verified Core release.
Do not substitute a sibling checkout or a helper selected through an environment variable.
The source gate and host compile are separate required checks before trusted publication.

## Common policy interfaces

Rust callers enable `policy-source` and use `allowit_core::policy`.
`PolicyValue` is a JSON wrapper around the existing portable value.
Its five tags are `Int`, `Bool`, `Str`, `Addr` and `List`. Integers use canonical decimal strings.
Address text remains opaque. Native adapters check native identities.

JavaScript and TypeScript callers import `@allowit/core`.

```ts
import { canonicalFunctions, type PolicyValue } from "@allowit/core";
const limit: PolicyValue = { Int: "9007199254740993" };
```

[Function metadata](typescript/canonical-functions.json) supplies common descriptions, second-argument shapes and semantic types.
Amount metadata assumes no asset, decimals or price normalization. Hosts and native adapters supply verified unit context.
Registry order does not prescribe source order. SDK engine derives source bindings and workflow projections.
The exported metadata hash identifies the exact JSON bytes shared by Rust and JavaScript.

`OwnerChain` is the contract between the SDK's npm owner workflows and a rail. The SDK holds the install, fund and
params-update workflows with their journal and recovery rules. A rail supplies `ownerChain`: the network's
`TransactionRecord` of a transaction, the record of an expired signed step, and, for a keypair wallet, the steps of
its account setup (`prepare`, `read`, `send`, `configuration`) and the check of the owner's policy approval.
A keypair wallet holds one asset. `WalletAsset` names it by its code and its issuer, as the policy does; the asset
of the network itself has `issuer: null`. Every place of the asset is optional. The host can state it in
`ReviewedPolicy.asset`, and the workflow hands it to `prepare` and `configuration`: in these three inputs, no asset
means the asset of the network itself. A rail can read the asset back from signed setup bytes in
`SignedKeypairSetup.asset`, and the funded amount as decimal text in `SignedKeypairSetup.amount`; a workflow then
checks a saved setup against its signed bytes. Each of these two fields is absent when the rail did not report it.
An absent asset there does not mean the asset of the network, and for an absent amount the workflow has only the
amount that it saved beside the bytes. Whether signed setup bytes set up the asset of a reviewed policy is the rail's
question: its optional `checkAsset` answers it for signed setup bytes and for a funding step that the service
prepared, and refuses other bytes with the typed code `asset_mismatch`.

`OwnerIntent` is what the owner asked for with one owner step that signs a transaction: the action
(`OwnerIntentAction`), the signed-in owner, the wallet kind, the `ReviewedPolicy` and, as the action needs them, the
wallet, the installation's identifier, the agent's key, the amount and the code hash of the owner's build. A host
takes each value from its page, which holds the owner's own input and the records that it shows (the reviewed policy,
its installation, the hash of a build), and copies none from the prepared step. Where a host takes a shown record
from a service, the comparison holds against the step and not against that service. A workflow hands the intent to
the rail's signing element with the step. This is the contract of a rail that makes the comparison: it compares the
two before the wallet opens and refuses a step that differs with the typed code `owner_step_differs` and a text that
names what differs, and it bounds what the service chooses and the owner does not review. A rail states in its own
documents whether its element makes the comparison. One intent can take more than one owner step: a creation on a
rail whose transaction does not hold it, or a change of values that the rail first stages. Each such step is held to
the same intent. The `action` of a step that stages values is `stage_params`, under the intent `update_params`.

The owner-review types (`OwnerReviewSnapshot`, `OwnerReview`, `OwnerReviewRow`, `PastDecision`, `OwnerAnswer` and the
types that they use) describe what a server answers about a request that waits for its policy owner and about a
policy's past decisions. They are types only: a client reads a snapshot with its own checks and verifies its hash.

The payment and wallet-kind types describe the values of the Rust modules in the same JSON form: `AssetDisplay`,
`Quantity`, `Settlement` and `LimitReport` (`vendor::input_asset`, `vendor::execution`), `PaidService`,
`PaymentChallenge`, `PaymentProof` and `SettledBy` (`vendor::paid_service`), and `WalletKindId` and `WalletKindInfo`
(`vendor::kinds`). `PaymentLimit`, `WalletLimits` and `OperationReports` describe the reports at the top level of a
status, receipt, limits or wallet document. Base units are decimal text.

Use `pnpm install --frozen-lockfile --ignore-scripts` for its development tools.
Run `pnpm generate` after changing the registry. `pnpm check` detects stale generated exports.
`pnpm test` checks a packed public consumer and the Rust/JavaScript integer roundtrip.
The npm archive contains interfaces, metadata, runtime exports and MIT terms. It excludes portable guest source.

## Typed parameter reads

`ctx.params[key].ok()` reads a required owner value as the type of its binding, or as the value that a
canonical rule takes:

```rust
let floor: i128 = ctx.params[SWAP_OUTPUT_FLOOR].ok();
allowit::payment_limit(ctx, &ctx.params[SWAP_LIMIT].ok())?;
```

The type is `i128`, `u64`, `u32`, `bool`, `Address`, `String`, `Vec<AllowitValue>`, `Vec<Address>` or
`AllowitValue`. The read returns the exact value. An unset key stops the run with `MissingParam`. A value
of another type or range stops it with `InvalidParam`. No zero, default or conversion stands in for the
value, and the run discards its writes. Rules keep their own range checks and asset units.
A rail that includes `core.rs` supplies the `mistyped() -> !` primitive, which aborts the native invocation.

## Operations

`allowit::operations` admits the request's op only when the owner's `operations` param names it.
It returns the op name for a `match`: `transfer`, `swap`, `deposit`, `redeem` or `custom`.
`Str` `*` admits every op. A `List` of `Str` admits `transfer`, `swap`, `deposit` or `redeem` by
name, `custom` any custom call, `custom.<function>` that function on any contract and
`custom:<contract>.<function>` that function on that contract. An empty list denies.
A function is 1 to 32 ASCII letters, digits or underscores. A contract is 1 or more ASCII letters
or digits. Core does not check a rail's address format. Each rail checks the addresses it supplies,
so an entry that names no address of the rail matches no request. No entry, not even `*`, admits a
custom call whose contract and function do not form such a name.

Two rules hold on every rail:

- A custom call never moves wallet funds. Only the general operations `transfer`, `deposit`,
  `swap` and `redeem` debit the wallet.
- A policy never re-enters the wallet, also on a rail that does not block re-entry natively.

`allowit::reentry_transfer` is the only exception. Core does not define it, so a policy that calls
it compiles only on a rail that implements it. On such a rail, every condition applies:

- only a Custom wallet has it, and the owner approves it at install;
- it moves one exact amount, which the transfer rules check;
- the wallet stores the policy state, nonce and replay marker before the transfer;
- its authorization is one-shot;
- no other re-entry occurs, and no allowance remains after it.

## Dependencies and releases

Every package in this repository releases the same annotated tag `vX.Y.Z`.
Consumers name a published tag and its minor version, and commit `Cargo.lock`.
The crate is at `crates/allowit-core`. The repository root is a virtual workspace with one member.
Host and portable interfaces use `allowit_core`.
Authored policy source keeps its restricted `allowit::` namespace. The source helper compiles
that embedded portable module independently, without host capabilities or dependencies.
The portable `String` has only the traits of a native contract string. Host code builds one with
`From` and reads it with `as_str`.

A host dependency names a tag and its minor version:

```toml
allowit-core = { git = "https://github.com/allowit-hq/allowit-core.git", tag = "v0.24.0", version = "0.24", default-features = false, features = ["client", "transport"] }
```

The crate supports its minimal `no_std` host profile. The policy evaluator requires `std`
for panic containment and synchronized write buffers. Native types and custody remain with rails.

Set the workspace version, merge the reviewed release, then annotate the merge commit with that tag.
Never move an existing tag. Registry publication is a separate operation.

## Build and test

Use Rust 1.98 with rustfmt and Clippy.

```sh
cargo build --locked --workspace --all-targets
cargo fmt --all --check
cargo check --locked -p allowit-core --no-default-features --lib
cargo test --locked -p allowit-core --features client,service,transport,policy-source,vendor
cargo clippy --locked -p allowit-core --all-targets --features client,service,transport,policy-source,vendor -- -D warnings
cargo test --locked -p allowit-core
cargo test --locked -p allowit-core --no-default-features --features std
python3 -m unittest discover -s scripts/tests
python3 scripts/check_dependencies.py
```

`cargo test` runs the hermetic tests: no socket, no network. An end-to-end test binds a local
socket for a fixture server. It carries `#[cfg_attr(not(feature = "e2e"), ignore = ...)]`, so the
default run lists it as ignored. The `e2e` feature runs the whole suite, end-to-end tests included:

```sh
cargo test --locked -p allowit-core --features client,service,transport,policy-source,vendor,e2e
```

`scripts/no-network.sh` runs a command with IP networking denied: on Linux in a systemd unit that
may create no IP socket (it uses `sudo`), on macOS in the built-in sandbox. CI runs the hermetic
tests through it, so a hermetic test that opens a socket, even on 127.0.0.1, fails:

```sh
cargo test --locked -p allowit-core --features client,service,transport,policy-source,vendor --no-run
scripts/no-network.sh cargo test --locked --offline -p allowit-core --features client,service,transport,policy-source,vendor
```

Mark a new test that needs a socket or the network with the `e2e` attribute.

[CI](.github/workflows/ci.yml) also checks default and explicit `std` policy profiles with Clippy
and the minimal host profile. The policy library links into its caller.
Each rail checks its native contract build in its own repository.

## Source and terms

The portable package originates in [the Stellar policy library][portable-source].
The retired compiler and bounded legacy model remain in [core's original source][legacy-source].

Every file of this repository is licensed under the [MIT License](LICENSE): the host modules, the portable
sources, the Python helper and corpus generator ([scripts/LICENSE](scripts/LICENSE)) and the test fixtures
([fixture terms](crates/allowit-core/tests/fixtures/LICENSE)). Dependencies retain their own terms.

[portable-source]: https://github.com/allowit-hq/allowit-contracts-stellar/tree/d0ae9be9e3d7a51e9ac4a1008ba207937aef36a2/crates/allowit
[legacy-source]: https://github.com/allowit-hq/allowit-core/tree/64ec4e989b878b13995c139832a5901e92b020fd
