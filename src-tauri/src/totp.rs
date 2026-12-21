use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Sha256, Sha512};
use url::Url;

use crate::error::{AppError, AppResult};
use crate::models::TotpCode;

type HmacSha1 = Hmac<Sha1>;
type HmacSha256 = Hmac<Sha256>;
type HmacSha512 = Hmac<Sha512>;

#[derive(Debug, Clone)]
pub struct TotpParams {
    pub secret: Vec<u8>,
    pub digits: u32,
    pub period: u32,
    pub algorithm: TotpAlg,
}

#[derive(Debug, Clone, Copy)]
pub enum TotpAlg {
    Sha1,
    Sha256,
    Sha512,
}

pub fn parse_totp(input: &str) -> AppResult<TotpParams> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AppError::msg("Empty TOTP secret"));
    }
    if trimmed.to_lowercase().starts_with("otpauth://") {
        parse_otpauth(trimmed)
    } else {
        Ok(TotpParams {
            secret: decode_base32(trimmed)?,
            digits: 6,
            period: 30,
            algorithm: TotpAlg::Sha1,
        })
    }
}

fn parse_otpauth(uri: &str) -> AppResult<TotpParams> {
    let parsed = Url::parse(uri).map_err(|_| AppError::msg("Invalid otpauth URI"))?;
    if parsed.scheme() != "otpauth" {
        return Err(AppError::msg("Invalid otpauth URI"));
    }
    let host = parsed.host_str().unwrap_or("").to_lowercase();
    if host != "totp" && !host.is_empty() {
        return Err(AppError::msg("Only TOTP otpauth URIs are supported"));
    }
    let mut secret = None;
    let mut digits = 6u32;
    let mut period = 30u32;
    let mut algorithm = TotpAlg::Sha1;
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "secret" => secret = Some(decode_base32(&v)?),
            "digits" => digits = v.parse().unwrap_or(6),
            "period" => period = v.parse().unwrap_or(30),
            "algorithm" => {
                algorithm = match v.to_uppercase().as_str() {
                    "SHA256" => TotpAlg::Sha256,
                    "SHA512" => TotpAlg::Sha512,
                    _ => TotpAlg::Sha1,
                }
            }
            _ => {}
        }
    }
    let secret = secret.ok_or_else(|| AppError::msg("otpauth URI is missing a secret"))?;
    Ok(TotpParams {
        secret,
        digits: digits.clamp(6, 8),
        period: period.max(1),
        algorithm,
    })
}

pub fn decode_base32(input: &str) -> AppResult<Vec<u8>> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '=')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    data_encoding::BASE32_NOPAD
        .decode(cleaned.as_bytes())
        .or_else(|_| data_encoding::BASE32.decode(cleaned.as_bytes()))
        .map_err(|_| AppError::msg("Invalid Base32 TOTP secret"))
}

pub fn generate_totp(params: &TotpParams, unix_time: u64) -> AppResult<String> {
    let counter = unix_time / params.period as u64;
    hotp(params, counter)
}

pub fn current_code(input: &str, unix_time: u64) -> AppResult<TotpCode> {
    let params = parse_totp(input)?;
    let code = generate_totp(&params, unix_time)?;
    let remaining = params.period - (unix_time % params.period as u64) as u32;
    Ok(TotpCode {
        code,
        period: params.period,
        remaining,
    })
}

fn hotp(params: &TotpParams, counter: u64) -> AppResult<String> {
    let msg = counter.to_be_bytes();
    let hmac = match params.algorithm {
        TotpAlg::Sha1 => {
            let mut mac = HmacSha1::new_from_slice(&params.secret).map_err(|_| AppError::msg("Invalid TOTP secret"))?;
            mac.update(&msg);
            mac.finalize().into_bytes().to_vec()
        }
        TotpAlg::Sha256 => {
            let mut mac = HmacSha256::new_from_slice(&params.secret).map_err(|_| AppError::msg("Invalid TOTP secret"))?;
            mac.update(&msg);
            mac.finalize().into_bytes().to_vec()
        }
        TotpAlg::Sha512 => {
            let mut mac = HmacSha512::new_from_slice(&params.secret).map_err(|_| AppError::msg("Invalid TOTP secret"))?;
            mac.update(&msg);
            mac.finalize().into_bytes().to_vec()
        }
    };
    let offset = (hmac[hmac.len() - 1] & 0x0f) as usize;
    let bin = ((hmac[offset] as u32 & 0x7f) << 24)
        | ((hmac[offset + 1] as u32) << 16)
        | ((hmac[offset + 2] as u32) << 8)
        | (hmac[offset + 3] as u32);
    let modulo = 10u32.pow(params.digits);
    Ok(format!("{:0width$}", bin % modulo, width = params.digits as usize))
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 6238 Appendix B, SHA1 seed "12345678901234567890"
    fn sha1_params() -> TotpParams {
        TotpParams {
            secret: b"12345678901234567890".to_vec(),
            digits: 8,
            period: 30,
            algorithm: TotpAlg::Sha1,
        }
    }

    #[test]
    fn rfc6238_sha1_vectors() {
        let p = sha1_params();
        let cases = [
            (59, "94287082"),
            (1111111109, "07081804"),
            (1111111111, "14050471"),
            (1234567890, "89005924"),
            (2000000000, "69279037"),
            (20000000000, "65353130"),
        ];
        for (time, expected) in cases {
            assert_eq!(generate_totp(&p, time).unwrap(), expected, "time {time}");
        }
    }

    #[test]
    fn six_digit_codes_from_rfc_vectors() {
        let mut p = sha1_params();
        p.digits = 6;
        assert_eq!(generate_totp(&p, 59).unwrap(), "287082");
        assert_eq!(generate_totp(&p, 1111111109).unwrap(), "081804");
    }

    #[test]
    fn parses_otpauth_uri() {
        let uri = "otpauth://totp/GitHub:octocat?secret=JBSWY3DPEHPK3PXP&issuer=GitHub&digits=6&period=30";
        let params = parse_totp(uri).unwrap();
        assert_eq!(params.digits, 6);
        assert_eq!(params.period, 30);
        let code = generate_totp(&params, 59).unwrap();
        assert_eq!(code.len(), 6);
    }
}
