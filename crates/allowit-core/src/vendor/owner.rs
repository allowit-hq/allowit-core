//! Owner capability inputs. Keys remain caller-owned.
use super::wallet::Signer;
use crate::client::error::Result;
use crate::client::store::Store;
pub struct Context<'a> {
    pub network: &'a str,
    pub backend: &'a str,
    pub authority: &'a crate::vendor::config::ServerAuthority,
    pub origin: &'a str,
    pub rpc_url: &'a str,
    /// Open caller-owned storage after the native preflight checks succeed.
    pub store: &'a dyn Fn() -> Result<Store>,
    pub signer: &'a dyn Signer,
    pub clock: &'a dyn Fn() -> Result<u64>,
}
/// The deployment of a contract wallet: the owner creates the wallet with the reviewed code
/// and funds it. That is one owner transaction, or several on a rail whose transaction does
/// not hold the whole creation: the rail's client signs each under `request_id`, and the
/// deployment is done when the wallet is installed.
pub struct Deploy<'a> {
    pub draft: &'a [u8],
    pub agent: &'a str,
    pub server: &'a str,
    /// The reviewed code. The owner's client compares its hash with the code that the creation
    /// names.
    pub executable: &'a [u8],
    pub request_id: &'a str,
    pub fee_limit: &'a str,
    /// The amount of the installed asset that the creation moves into the wallet, as decimal
    /// text. `None` moves none.
    pub amount: Option<&'a str>,
    /// The amount of the network's fee asset that the creation moves into the wallet for the
    /// network fees that it repays, as decimal text, when the installed asset is another asset.
    pub fee_asset_amount: Option<&'a str>,
}
pub struct Activate<'a> {
    pub document: &'a [u8],
    pub agent: Option<&'a str>,
    pub server: Option<&'a str>,
    pub request_id: &'a str,
}
/// The setup of an agent's own wallet: one owner transaction sets it up for one agent and one
/// server, in the asset that the owner confirmed.
pub struct Setup<'a> {
    pub agent: &'a str,
    pub server: &'a str,
    pub request_id: &'a str,
    pub fee_per_operation: &'a str,
    /// The amount that the setup makes available for the agent's payments, as decimal text in
    /// the asset of `asset`. What the rail signs for it is the rail's: one rail moves the amount
    /// from the owner's account into the wallet in the setup transaction, another approves it as
    /// the wallet's allowance and moves nothing. `None` makes nothing available yet.
    pub amount: Option<&'a str>,
    /// The asset that the owner confirmed for the wallet. Every setup names it: a wallet is set
    /// up in one asset, and a setup without it would sign for an asset that only the server
    /// chose. The rail compares it with the asset that this setup signs for: the asset of the
    /// server's template, or the asset of the transaction that an earlier run of the same
    /// request signed. It refuses a difference before it signs or sends a transaction.
    pub asset: &'a NativeWalletAsset,
}
/// An owner step that a host asks the owner to confirm before the rail signs it. Each names the
/// amount that the owner typed, as decimal text in the installed asset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Question<'a> {
    /// The setup of a Native wallet, with the amount of [`Setup::amount`].
    Setup { amount: Option<&'a str> },
    /// The deployment of a Native wallet that binds a reviewed policy, with its amount.
    NativeDeploy { amount: Option<&'a str> },
    /// A refill of an installed wallet by `amount`.
    Fund { amount: &'a str },
}
/// The asset of a Native wallet: the asset's code and, for an issued asset, its issuer. The
/// server's wallet template of a network states the asset of a new wallet, and an owner confirms
/// one in [`Setup::asset`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeWalletAsset {
    /// The asset's code, or the code of the network's own asset.
    pub symbol: String,
    /// The issuer of an issued asset; `None` for the network's own asset.
    pub issuer: Option<String>,
}
/// The asset that a setup would sign for, and where the rail found it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupAsset<'a> {
    /// The asset of the server's wallet template: a new setup would sign for it.
    Template(&'a NativeWalletAsset),
    /// The asset of the setup transaction that an earlier run of the same request signed: a
    /// resume would send or settle that transaction.
    Signed(&'a NativeWalletAsset),
}
impl NativeWalletAsset {
    /// The asset in a message: its code, and the issuer of an issued asset in full, so that two
    /// assets of one code read differently.
    fn label(&self) -> String {
        match &self.issuer {
            Some(issuer) => format!("{} of issuer {issuer}", self.symbol),
            None => self.symbol.clone(),
        }
    }
}
impl Setup<'_> {
    /// Refuses, with the code `asset_mismatch`, a setup whose asset differs from the asset that
    /// the owner confirmed. `found` is the asset that the rail would sign or resume for. A rail
    /// calls this before it signs or sends a transaction of the setup, so the refusal states
    /// that this run signed and sent none.
    pub fn check_asset(&self, found: SetupAsset<'_>) -> Result<()> {
        let confirmed = self.asset;
        let (asset, lead, next) = match found {
            SetupAsset::Template(asset) => (
                asset,
                "The server's wallet template names",
                "to set the wallet up in it",
            ),
            SetupAsset::Signed(asset) => (
                asset,
                "This request ID holds a signed setup in",
                "to resume that setup, or use a new request ID",
            ),
        };
        if asset == confirmed {
            return Ok(());
        }
        Err(crate::client::error::Error::coded(
            "asset_mismatch",
            format!(
                "{lead} {}; the owner confirmed {}. This run signed no transaction and sent none. Confirm {} {next}.",
                asset.label(),
                confirmed.label(),
                asset.label(),
            ),
        ))
    }
}
/// Typed edits of a draft's params through the backend's owner route. The backend checks each
/// value against the param's type and range and refuses an invalid value.
pub struct EditParams<'a> {
    pub draft: &'a [u8],
    pub changes: &'a std::collections::BTreeMap<String, crate::policy::PolicyValue>,
}
/// One revision of a draft in the owner's words. It can change the source.
pub struct Revise<'a> {
    pub draft: &'a [u8],
    pub instruction: &'a str,
}
/// An owner-signed change of installed params on an active wallet.
pub struct UpdateParams<'a> {
    /// The owner's deployment or activation document of the installed policy.
    pub document: &'a [u8],
    /// Each changed param with its complete new typed value.
    pub changes: &'a std::collections::BTreeMap<String, crate::policy::PolicyValue>,
    pub request_id: &'a str,
    /// The configuration revision that the owner reviewed, when the owner names one.
    pub expected_revision: Option<u64>,
    pub fee_limit: &'a str,
}
/// One owner action on an installed wallet, for [`WalletStep`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalletStepAction<'a> {
    /// End the agent's payments. The wallet keeps what it holds, and its owner can resume it.
    Pause,
    /// Let the agent pay again.
    Resume,
    /// Return funds to the owner: `amount` of the installed asset, as decimal text, or every
    /// spendable amount of the wallet when `None`. The wallet stays.
    Withdraw { amount: Option<&'a str> },
    /// Close a wallet of a kind that closes: it returns what it holds to its owner and leaves
    /// its network.
    Close,
}
/// One owner step on an installed wallet that needs no server: the rail builds the step from
/// the owner's document and the owner's RPC endpoint, the owner's key signs it, and the rail
/// sends it to the network. Nothing of it asks the server of [`Context`], so the owner can end
/// the agent's payments and take the funds back while that server does not answer.
pub struct WalletStep<'a> {
    /// The owner's deployment, funding or update document of the installed policy.
    pub document: &'a [u8],
    pub action: WalletStepAction<'a>,
    pub request_id: &'a str,
    pub fee_limit: &'a str,
    /// The owner's confirmation of one transaction, before the owner's key signs it. The rail
    /// calls it once for each transaction that the step signs, with what that transaction does
    /// in the rail's own words: the network, the wallet, the action, and every key that gains
    /// or loses authority and every amount and recipient that the transaction names. An error
    /// ends the step: that transaction is not signed. A step whose result the ledger already
    /// shows signs nothing and asks nothing, and so does a run that sends a transaction which
    /// an earlier run of the same request ID signed.
    pub confirm: &'a dyn Fn(&str) -> Result<()>,
}
/// One compared fact of a verification: what the owner's document approves and what the
/// ledger holds.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Comparison {
    /// The compared fact, such as `executable`, `source`, `params` or `walletKind`.
    pub field: String,
    pub expected: serde_json::Value,
    pub observed: serde_json::Value,
    pub matches: bool,
}
impl Comparison {
    pub fn new(field: &str, expected: serde_json::Value, observed: serde_json::Value) -> Self {
        Self {
            field: field.into(),
            matches: expected == observed,
            expected,
            observed,
        }
    }
}
/// The usage that a wallet has recorded, in installed-asset units.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Counters {
    #[serde(with = "decimal")]
    pub spent_total: i128,
    #[serde(with = "decimal")]
    pub spent_daily: i128,
    /// The UTC day number that `spent_daily` counts.
    pub spent_day: u64,
    pub calls: u64,
    /// The next request nonce.
    pub nonce: u64,
}
/// The state that verification read from the ledger.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StateReadback {
    pub wallet: String,
    pub wallet_kind: Option<crate::vendor::kinds::WalletKind>,
    /// The installed configuration revision.
    pub revision: u64,
    pub paused: bool,
    /// Where the counters are recorded: `ledger` for a wallet that enforces its policy
    /// on-chain, `server` for a wallet whose policy the server enforces.
    pub counters_from: String,
    pub counters: Option<Counters>,
    /// Param key to its installed typed value.
    pub params: std::collections::BTreeMap<String, crate::policy::PolicyValue>,
    /// The ledger height of the read.
    pub observed_height: u64,
}
/// The result of comparing the owner's local document with the ledger. `matches` is true only
/// when every comparison matches.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Verification {
    pub policy_id: String,
    pub network: String,
    pub matches: bool,
    pub comparisons: Vec<Comparison>,
    pub state: StateReadback,
}
impl Verification {
    /// Build a verification whose `matches` follows its comparisons. No comparison is not a match.
    pub fn new(
        policy_id: String,
        network: String,
        comparisons: Vec<Comparison>,
        state: StateReadback,
    ) -> Self {
        Self {
            matches: !comparisons.is_empty() && comparisons.iter().all(|c| c.matches),
            policy_id,
            network,
            comparisons,
            state,
        }
    }
}
/// What the server evaluates before it signs: the complete source, the evidence functions that
/// the source calls on the host, and the params.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HostPlacement {
    pub source: String,
    pub source_hash: String,
    /// Every rule that the source calls, in source order. The server evaluates all of them.
    pub rules: Vec<String>,
    /// Host evidence functions that the source calls. They never run on-chain.
    pub evidence_functions: Vec<String>,
    pub params: std::collections::BTreeMap<String, crate::policy::PolicyValue>,
}
/// What the wallet enforces on each invocation.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NativePlacement {
    pub wallet_kind: crate::vendor::kinds::WalletKind,
    pub enforcement: crate::vendor::kinds::Enforcement,
    /// The ordered rules that the wallet checks on-chain. Empty when the server alone enforces
    /// the policy; a compiled source enforces every rule it calls.
    pub rules: Vec<String>,
    /// The source that the wallet compiled, when the wallet kind compiles source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The params that the wallet stores: none when the server alone enforces the policy, the
    /// canonical params for a standard wallet and every param for a compiled source.
    pub params: std::collections::BTreeMap<String, crate::policy::PolicyValue>,
}
/// A draft as its two placements: the host part and the native part of one policy.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairedExport {
    pub policy_id: String,
    pub network: String,
    pub host: HostPlacement,
    pub native: NativePlacement,
}
impl PairedExport {
    /// Pair the placements of one checked source. `rules` are the rules that the source calls in
    /// order, `prefix` the ordered canonical prefix, and `evidence_functions` its host calls.
    #[allow(clippy::too_many_arguments)]
    pub fn of(
        policy_id: String,
        network: String,
        kind: crate::vendor::kinds::WalletKind,
        source: String,
        source_hash: String,
        rules: Vec<String>,
        prefix: Vec<String>,
        evidence_functions: Vec<String>,
        params: std::collections::BTreeMap<String, crate::policy::PolicyValue>,
    ) -> Self {
        use crate::vendor::kinds::{Enforcement, WalletKind};
        let (enforcement, native_rules, native_source, native_params) = match kind {
            WalletKind::Native | WalletKind::Simple => {
                (Enforcement::Offchain, Vec::new(), None, Default::default())
            }
            // A standard wallet admits only the canonical params.
            WalletKind::Standard => (
                Enforcement::Onchain,
                prefix,
                None,
                params
                    .iter()
                    .filter(|(key, _)| {
                        crate::vendor::kinds::STANDARD_PARAMS.contains(&key.as_str())
                    })
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
            ),
            WalletKind::Custom => (
                Enforcement::Onchain,
                rules.clone(),
                Some(source.clone()),
                params.clone(),
            ),
        };
        Self {
            policy_id,
            network,
            host: HostPlacement {
                source,
                source_hash,
                rules,
                evidence_functions,
                params,
            },
            native: NativePlacement {
                wallet_kind: kind,
                enforcement,
                rules: native_rules,
                source: native_source,
                params: native_params,
            },
        }
    }
}
/// Canonical decimal text for integers beyond the JSON number range.
mod decimal {
    pub fn serialize<S: serde::Serializer>(v: &i128, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(v)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<i128, D::Error> {
        use serde::de::Error;
        let text = <String as serde::Deserialize>::deserialize(d)?;
        let value = text.parse::<i128>().map_err(D::Error::custom)?;
        if value.to_string() != text {
            return Err(D::Error::custom("Expected canonical decimal text"));
        }
        Ok(value)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::PolicyValue;
    use crate::vendor::kinds::{Enforcement, WalletKind};
    use allowit::AllowitValue as V;
    fn params() -> std::collections::BTreeMap<String, PolicyValue> {
        [
            ("daily_spending_limit".to_owned(), PolicyValue(V::Int(5))),
            ("report_limit".to_owned(), PolicyValue(V::Int(2))),
        ]
        .into()
    }
    fn state() -> StateReadback {
        StateReadback {
            wallet: "wallet".into(),
            wallet_kind: Some(WalletKind::Standard),
            revision: 2,
            paused: false,
            counters_from: "ledger".into(),
            counters: Some(Counters {
                spent_total: i128::MAX,
                spent_daily: 7,
                spent_day: 20_769,
                calls: 3,
                nonce: 4,
            }),
            params: params(),
            observed_height: 9,
        }
    }
    #[test]
    fn verification_matches_only_when_every_comparison_matches() {
        let same = Comparison::new("source", "a".into(), "a".into());
        let other = Comparison::new("params", "a".into(), "b".into());
        assert!(same.matches && !other.matches);
        let verify = |c: Vec<Comparison>| Verification::new("p".into(), "n".into(), c, state());
        assert!(verify(vec![same.clone()]).matches);
        assert!(!verify(vec![same, other]).matches);
        assert!(!verify(vec![]).matches);
    }
    #[test]
    fn verification_wire_form_is_stable_and_keeps_wide_counters() {
        let v = Verification::new(
            "p".into(),
            "n".into(),
            vec![Comparison::new(
                "walletKind",
                "standard".into(),
                "standard".into(),
            )],
            state(),
        );
        let wire = serde_json::to_value(&v).unwrap();
        assert_eq!(
            wire["state"]["counters"]["spentTotal"],
            i128::MAX.to_string()
        );
        assert_eq!(wire["state"]["walletKind"], "standard");
        assert_eq!(wire["state"]["revision"], 2);
        assert_eq!(wire["state"]["params"]["daily_spending_limit"]["Int"], "5");
        assert_eq!(wire["comparisons"][0]["field"], "walletKind");
        assert_eq!(serde_json::from_value::<Verification>(wire).unwrap(), v);
        assert!(
            serde_json::from_value::<Counters>(serde_json::json!({"spentTotal":"01",
                "spentDaily":"0","spentDay":0,"calls":0,"nonce":0}))
            .is_err()
        );
    }
    #[test]
    fn paired_export_separates_what_the_server_evaluates_from_what_the_wallet_enforces() {
        let pair = |kind| {
            PairedExport::of(
                "p".into(),
                "n".into(),
                kind,
                "source".into(),
                "hash".into(),
                vec![
                    "operations".into(),
                    "payment_limit".into(),
                    "destinations".into(),
                ],
                vec!["operations".into(), "payment_limit".into()],
                vec!["catalog::report".into()],
                params(),
            )
        };
        for kind in [WalletKind::Native, WalletKind::Simple] {
            let p = pair(kind);
            assert_eq!(p.native.enforcement, Enforcement::Offchain);
            assert!(p.native.rules.is_empty() && p.native.params.is_empty());
            assert_eq!(p.host.rules.len(), 3);
        }
        let standard = pair(WalletKind::Standard);
        assert_eq!(standard.native.rules, ["operations", "payment_limit"]);
        assert_eq!(standard.native.source, None);
        let custom = pair(WalletKind::Custom);
        assert_eq!(custom.native.rules, custom.host.rules);
        assert_eq!(custom.native.source.as_deref(), Some("source"));
        // A standard wallet stores only canonical params; a compiled source stores every param.
        assert_eq!(
            standard.native.params.keys().collect::<Vec<_>>(),
            ["daily_spending_limit"]
        );
        assert_eq!(custom.native.params, custom.host.params);
        // Evidence functions stay with the host in every placement.
        for p in [standard, custom] {
            assert_eq!(p.host.evidence_functions, ["catalog::report"]);
            assert_eq!(p.host.params, params());
            let wire = serde_json::to_value(&p).unwrap();
            assert_eq!(serde_json::from_value::<PairedExport>(wire).unwrap(), p);
        }
    }
}
#[cfg(test)]
mod setup_asset {
    use super::{NativeWalletAsset, Setup, SetupAsset};

    fn setup<'a>(amount: Option<&'a str>, asset: &'a NativeWalletAsset) -> Setup<'a> {
        Setup {
            agent: "agent",
            server: "server",
            request_id: "setup-0001",
            fee_per_operation: "100",
            amount,
            asset,
        }
    }
    fn issued(issuer: &str) -> NativeWalletAsset {
        NativeWalletAsset {
            symbol: "TKN".into(),
            issuer: Some(issuer.into()),
        }
    }
    /// The found asset is the confirmed one, or the setup is refused: another code, another
    /// issuer of the same code, and an issued asset in place of the network's own.
    #[test]
    fn a_setup_asset_that_differs_from_the_confirmed_asset_is_refused() {
        let own = NativeWalletAsset {
            symbol: "OWN".into(),
            issuer: None,
        };
        let (first, second) = (issued("ISSUER-ONE"), issued("ISSUER-TWO"));
        for (confirmed, found) in [(&own, &first), (&first, &own), (&first, &second)] {
            let request = setup(Some("20"), confirmed);
            for found in [SetupAsset::Template(found), SetupAsset::Signed(found)] {
                let refused = request.check_asset(found).unwrap_err();
                assert_eq!(refused.api_code.as_deref(), Some("asset_mismatch"));
                assert!(
                    refused
                        .message
                        .contains("signed no transaction and sent none")
                );
            }
            assert!(request.check_asset(SetupAsset::Template(confirmed)).is_ok());
            assert!(request.check_asset(SetupAsset::Signed(confirmed)).is_ok());
        }
        // Each text names both assets in full and the step that the owner takes next.
        let request = setup(None, &first);
        assert_eq!(
            request
                .check_asset(SetupAsset::Template(&second))
                .unwrap_err()
                .message,
            "The server's wallet template names TKN of issuer ISSUER-TWO; the owner confirmed TKN of issuer ISSUER-ONE. This run signed no transaction and sent none. Confirm TKN of issuer ISSUER-TWO to set the wallet up in it."
        );
        assert_eq!(
            request
                .check_asset(SetupAsset::Signed(&own))
                .unwrap_err()
                .message,
            "This request ID holds a signed setup in OWN; the owner confirmed TKN of issuer ISSUER-ONE. This run signed no transaction and sent none. Confirm OWN to resume that setup, or use a new request ID."
        );
    }
}
