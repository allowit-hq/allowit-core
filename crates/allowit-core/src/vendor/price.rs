//! The answer of a rail's `price` evidence function, in one form for every rail.
//!
//! A rail observes a price on its own ledger and answers a [`PriceObservation`]. A host decodes
//! that form and no other: it reads no rail's own fields, and it shows every amount with the
//! precision that the observation states. A rail registers the function under [`FUNCTION`] in
//! its `RailPlugin::policy_functions` and builds its answer with [`PriceObservation::to_value`].
//!
//! The query that an observation answers has the same units: its amount is in base units of the
//! priced asset, and its expected price is display units of the quote asset for one display
//! unit of the priced asset, scaled by [`PRICE_SCALE`]. A host compares the observed price with
//! the expected one and the observed depth with the amount, so a rail reads the query in these
//! units whatever the precision of its assets is.
//!
//! Units:
//!
//! - A price is display units of the quote asset for one display unit of the priced asset,
//!   scaled by [`PRICE_SCALE`]: it depends on no asset's own precision. [`share_price`] computes
//!   it for a vault from base units. A price below one part in [`PRICE_SCALE`] reads as zero.
//! - Every other amount is in base units. An amount of a vault's asset has the precision
//!   [`VaultObservation::asset_decimals`], and an amount of its shares has
//!   [`VaultObservation::share_decimals`]. The observation states both: a host assumes neither.
//!   A market observation states no precision: its depth is for the comparison with the query's
//!   amount, and a host that shows it takes the precision from the asset of the query.
//! - No amount and no price is negative: [`PriceObservation::from_value`] refuses one.
use crate::vendor::error::{Error, Result};
use crate::vendor::input::asset::units_decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The name of the evidence function that answers a [`PriceObservation`].
pub const FUNCTION: &str = "price";
/// The decimal places of a price.
pub const PRICE_DECIMALS: u8 = 7;
/// The scale of a price: ten to the power of [`PRICE_DECIMALS`].
pub const PRICE_SCALE: i128 = 10_000_000;

/// What a rail observed for one price query.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PriceObservation {
    /// The observed price, scaled by [`PRICE_SCALE`].
    #[serde(with = "decimal")]
    pub price: i128,
    /// How much of the priced asset the observation covers inside the query's band, in base
    /// units of that asset: for a market, what its offers inside the band take; for a vault,
    /// the quoted shares, and zero when its price is outside the band, when it cannot execute
    /// the quoted amount, or when the rail bound no code (`vault.executable` false or
    /// `vault.code` absent).
    #[serde(with = "decimal")]
    pub depth: i128,
    /// The average price of the recent trades, scaled by [`PRICE_SCALE`]; zero without trades.
    /// A vault has no trades.
    #[serde(with = "decimal")]
    pub trade_average: i128,
    /// The count of the recent trades behind `trade_average`.
    pub trades: u32,
    /// The time of the observed ledger, in Unix seconds.
    pub observed_at: u64,
    /// Where the rail read the observation, for a person: no host decides by it.
    pub source: String,
    /// The vault that answered, for a price of a vault's share. A market observation has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault: Option<VaultObservation>,
}

/// What a rail read of a vault for a price of its share: the redemption of `shares`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultObservation {
    /// The vault's asset, as its rail names it.
    pub asset: String,
    /// The asset's code, when the rail knows one.
    #[serde(default)]
    pub asset_code: Option<String>,
    /// The precision of every amount of the asset in this observation: `paid`, `reserves` and
    /// `held_value`.
    pub asset_decimals: u8,
    /// The precision of every amount of shares in this observation: `shares`, `share_supply`
    /// and `held`.
    pub share_decimals: u8,
    /// The shares that the observation redeems, in base units.
    #[serde(with = "decimal")]
    pub shares: i128,
    /// What the vault pays for `shares`, in base units of the asset.
    #[serde(with = "decimal")]
    pub paid: i128,
    /// Whether the vault can execute the redemption of `shares` for `paid` in the observed
    /// ledger, by the rail's own reading of the vault. A rail that cannot read it answers
    /// `false`.
    pub executable: bool,
    /// The one finalized ledger that every figure of this observation came from, by its number
    /// on its rail.
    pub ledger: u64,
    /// The code that the vault runs, as its rail names it, when the host named the code that it
    /// approved in the facts of the call and the rail read the vault as running exactly that
    /// code. A rail that binds no code leaves it out, and a host that requires approved code
    /// refuses an observation without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The asset that the vault holds, in base units, when the rail read it.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "optional_decimal"
    )]
    pub reserves: Option<i128>,
    /// The vault's shares in existence, in base units, when the rail read them.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "optional_decimal"
    )]
    pub share_supply: Option<i128>,
    /// The shares of the holder that the query names, in base units.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "optional_decimal"
    )]
    pub held: Option<i128>,
    /// What the vault pays for `held`, in base units of the asset.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "optional_decimal"
    )]
    pub held_value: Option<i128>,
}

impl PriceObservation {
    /// The observation as the value that a rail's evidence function answers.
    pub fn to_value(&self) -> Result<Value> {
        serde_json::to_value(self).map_err(|_| Error::config("Cannot encode the price observation"))
    }
    /// The observation that a rail's evidence function answered. Any other form is refused: a
    /// host reads no rail's own fields. The form is a JSON object, and so is its `vault`. A
    /// vault's depth is zero or the quoted shares, and it is the quoted shares only when the rail
    /// bound the vault's code and read that the vault can execute the redemption: an observation
    /// that claims other depth is refused.
    pub fn from_value(value: &Value) -> Result<Self> {
        let refused = || Error::config("The rail's price observation is not in the common form");
        // Serde also reads a struct from a positional array: the form is an object only.
        if !value.is_object() || !matches!(value.get("vault"), None | Some(Value::Object(_))) {
            return Err(refused());
        }
        let read = Self::deserialize(value).map_err(|_| refused())?;
        if let Some(v) = &read.vault
            && read.depth > 0
            && (read.depth != v.shares
                || !v.executable
                || v.code.as_deref().is_none_or(str::is_empty))
        {
            return Err(refused());
        }
        let vault = read.vault.iter().flat_map(|v| {
            [
                Some(v.shares),
                Some(v.paid),
                v.reserves,
                v.share_supply,
                v.held,
                v.held_value,
            ]
        });
        let amounts = [Some(read.price), Some(read.depth), Some(read.trade_average)];
        if amounts
            .into_iter()
            .chain(vault)
            .flatten()
            .any(|amount| amount < 0)
        {
            return Err(refused());
        }
        Ok(read)
    }
    /// The price as decimal text.
    pub fn price_text(&self) -> String {
        scaled_text(self.price)
    }
    /// The average price of the recent trades as decimal text.
    pub fn trade_average_text(&self) -> String {
        scaled_text(self.trade_average)
    }
}

impl VaultObservation {
    /// An amount of the vault's asset as decimal text, with the asset's own precision.
    pub fn asset_text(&self, units: i128) -> String {
        signed_text(units, self.asset_decimals)
    }
    /// An amount of the vault's shares as decimal text, with the shares' own precision.
    pub fn share_text(&self, units: i128) -> String {
        signed_text(units, self.share_decimals)
    }
}

/// The price of a vault's share from a redemption: `paid` base units of the asset for `shares`
/// base units of shares, as display units of the asset for one whole share, scaled by
/// [`PRICE_SCALE`] and rounded down. `None` without shares, for a negative amount or on
/// overflow of the result or of its scale.
pub fn share_price(
    paid: i128,
    shares: i128,
    asset_decimals: u8,
    share_decimals: u8,
) -> Option<i128> {
    if paid < 0 || shares <= 0 {
        return None;
    }
    // paid * 10^share_decimals * PRICE_SCALE / (shares * 10^asset_decimals), with the powers of
    // ten cancelled first and the product kept in 256 bits, so that the result is exact.
    let up = i32::from(share_decimals) + i32::from(PRICE_DECIMALS) - i32::from(asset_decimals);
    let ten = |exponent: i32| 10u128.checked_pow(exponent.unsigned_abs());
    let (paid, shares) = (paid.unsigned_abs(), shares.unsigned_abs());
    let price = if up >= 0 {
        mul_div(paid, ten(up)?, shares)?
    } else {
        match ten(up).and_then(|power| shares.checked_mul(power)) {
            Some(denominator) => paid / denominator,
            // A denominator beyond 128 bits is more than any amount: the price reads as zero.
            None => 0,
        }
    };
    i128::try_from(price).ok()
}

/// `a * b / d`, rounded down, with the product in 256 bits; `None` when the quotient does not
/// fit 128 bits or `d` is zero.
fn mul_div(a: u128, b: u128, d: u128) -> Option<u128> {
    if d == 0 {
        return None;
    }
    const LOW: u128 = u64::MAX as u128;
    let (a1, a0, b1, b0) = (a >> 64, a & LOW, b >> 64, b & LOW);
    let (p00, p01, p10, p11) = (a0 * b0, a0 * b1, a1 * b0, a1 * b1);
    let middle = (p00 >> 64) + (p01 & LOW) + (p10 & LOW);
    let low = (p00 & LOW) | (middle << 64);
    let high = p11 + (p01 >> 64) + (p10 >> 64) + (middle >> 64);
    if high >= d {
        return None;
    }
    // Long division of (high, low) by d, one bit at a time.
    let (mut rest, mut quotient) = (high, 0u128);
    for bit in (0..128).rev() {
        let carry = rest >> 127;
        rest = (rest << 1) | ((low >> bit) & 1);
        quotient <<= 1;
        if carry == 1 || rest >= d {
            rest = rest.wrapping_sub(d);
            quotient |= 1;
        }
    }
    Some(quotient)
}

fn scaled_text(value: i128) -> String {
    signed_text(value, PRICE_DECIMALS)
}
fn signed_text(units: i128, decimals: u8) -> String {
    let sign = if units < 0 { "-" } else { "" };
    format!("{sign}{}", units_decimal(units.unsigned_abs(), decimals))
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
/// The same for an amount that a rail may leave out.
mod optional_decimal {
    pub fn serialize<S: serde::Serializer>(v: &Option<i128>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(value) => s.collect_str(value),
            None => s.serialize_none(),
        }
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<i128>, D::Error> {
        super::decimal::deserialize(d).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn vault() -> PriceObservation {
        PriceObservation {
            price: 10_500_000,
            depth: 2_000_000,
            trade_average: 0,
            trades: 0,
            observed_at: 1_800_000_000,
            source: "a vault".into(),
            vault: Some(VaultObservation {
                asset: "asset".into(),
                asset_code: Some("USDC".into()),
                asset_decimals: 6,
                share_decimals: 6,
                shares: 2_000_000,
                paid: 2_100_000,
                executable: true,
                ledger: 42,
                code: Some("code".into()),
                reserves: Some(9_000_000),
                share_supply: None,
                held: None,
                held_value: None,
            }),
        }
    }

    #[test]
    fn an_observation_keeps_its_form_and_states_its_precision() {
        let value = vault().to_value().unwrap();
        assert_eq!(
            value,
            json!({
                "price": "10500000", "depth": "2000000", "tradeAverage": "0", "trades": 0,
                "observedAt": 1_800_000_000u64, "source": "a vault",
                "vault": {
                    "asset": "asset", "assetCode": "USDC", "assetDecimals": 6, "shareDecimals": 6,
                    "shares": "2000000", "paid": "2100000", "executable": true, "ledger": 42,
                    "code": "code", "reserves": "9000000",
                },
            })
        );
        assert_eq!(PriceObservation::from_value(&value).unwrap(), vault());
        let read = vault();
        let seen = read.vault.as_ref().unwrap();
        assert_eq!(read.price_text(), "1.05");
        assert_eq!(seen.asset_text(seen.paid), "2.1");
        assert_eq!(seen.share_text(seen.shares), "2");
        // A market observation has no vault.
        let market = PriceObservation {
            vault: None,
            ..vault()
        };
        let value = market.to_value().unwrap();
        assert!(value.get("vault").is_none());
        assert_eq!(PriceObservation::from_value(&value).unwrap(), market);
    }

    #[test]
    fn a_host_reads_no_other_form() {
        let good = vault().to_value().unwrap();
        // A vault that states no precision of its asset, a rail's own field, a number in place
        // of decimal text, and decimal text that is not canonical.
        let mut unstated = good.clone();
        unstated["vault"]
            .as_object_mut()
            .unwrap()
            .remove("assetDecimals");
        let mut own = good.clone();
        own["vault"]["slot"] = json!(7);
        let mut number = good.clone();
        number["price"] = json!(10_500_000);
        let mut padded = good.clone();
        padded["vault"]["paid"] = json!("02100000");
        // No amount and no price is negative.
        let mut negative_depth = good.clone();
        negative_depth["depth"] = json!("-1");
        let mut negative_amount = good.clone();
        negative_amount["vault"]["reserves"] = json!("-9000000");
        // A positional array, here or in place of the vault.
        let array = json!([
            "10500000",
            "2000000",
            "0",
            0,
            1_800_000_000u64,
            "a vault",
            null
        ]);
        let mut vault_array = good.clone();
        vault_array["vault"] = json!(["asset", "USDC", 6, 6, "2000000", "2100000", true, 42]);
        // Depth of a vault whose rail bound no code, or that cannot execute the redemption.
        let mut unbound = good.clone();
        unbound["vault"].as_object_mut().unwrap().remove("code");
        let mut unexecutable = good.clone();
        unexecutable["vault"]["executable"] = json!(false);
        // Depth beyond the quoted shares, which are all that the rail read as executable.
        let mut deeper = good.clone();
        deeper["depth"] = json!("2000001");
        for value in [
            unstated,
            own,
            number,
            padded,
            negative_depth,
            negative_amount,
            array,
            vault_array,
            unbound.clone(),
            unexecutable.clone(),
            deeper,
        ] {
            assert!(PriceObservation::from_value(&value).is_err(), "{value}");
        }
    }

    /// Without depth, a vault may state that it binds no code or cannot execute the redemption.
    #[test]
    fn a_vault_without_depth_may_bind_no_code_and_execute_nothing() {
        let mut quote = vault();
        quote.depth = 0;
        let v = quote.vault.as_mut().unwrap();
        v.code = None;
        v.executable = false;
        let value = quote.to_value().unwrap();
        assert_eq!(PriceObservation::from_value(&value).unwrap(), quote);
    }

    #[test]
    fn a_share_price_is_in_display_units_whatever_the_precisions_are() {
        // One for one at 18 decimals on both sides: the precisions cancel before they multiply.
        let one = 10i128.pow(18);
        assert_eq!(share_price(one, one, 18, 18), Some(PRICE_SCALE));
        assert_eq!(share_price(3 * one, 2 * one, 18, 18), Some(15_000_000));
        // An asset with more decimals than the shares and the price together.
        assert_eq!(share_price(one, 1, 18, 0), Some(PRICE_SCALE));
        assert_eq!(share_price(5, 1, 18, 0), Some(0));
        // Exact where an intermediate product passes 128 bits, and zero where the denominator
        // passes them.
        let big = 10i128.pow(32);
        assert_eq!(share_price(big, big + 1, 18, 18), Some(9_999_999));
        assert_eq!(share_price(i128::MAX, i128::MAX, 0, 0), Some(PRICE_SCALE));
        assert_eq!(share_price(1, i128::MAX, 8, 0), Some(0));
        assert_eq!(mul_div(u128::MAX, u128::MAX, u128::MAX), Some(u128::MAX));
        assert_eq!(mul_div(u128::MAX, 2, 1), None);
        assert_eq!(mul_div(1, 1, 0), None);
        // 2.1 of an asset with 6 decimals for 2 shares with 6 decimals: 1.05 a share.
        assert_eq!(share_price(2_100_000, 2_000_000, 6, 6), Some(10_500_000));
        // The same redemption of an asset with 7 decimals and shares with 18.
        assert_eq!(
            share_price(21_000_000, 2_000_000_000_000_000_000, 7, 18),
            Some(10_500_000)
        );
        // Rounded down; no price without shares, for a negative amount or on overflow.
        assert_eq!(share_price(1, 3, 0, 0), Some(3_333_333));
        assert_eq!(share_price(1, 0, 6, 6), None);
        assert_eq!(share_price(-1, 1, 6, 6), None);
        assert_eq!(share_price(i128::MAX, 1, 6, 6), None);
        assert_eq!(share_price(1, 1, 6, 60), None);
    }
}
