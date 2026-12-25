//! Shared customer and address input validation.

use crate::AppError;
use serde::Deserialize;

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CustomerInput {
    pub email: String,
    pub full_name: String,
    pub status: String,
}

impl CustomerInput {
    pub fn validate(self) -> Result<Self, AppError> {
        let email = self.email.trim();
        let full_name = self.full_name.trim();
        if !email.is_ascii()
            || !(3..=254).contains(&email.len())
            || email.bytes().any(|byte| !(b'!'..=b'~').contains(&byte))
            || email.matches('@').count() != 1
        {
            return Err(AppError::validation_field(
                "email",
                "must be a valid ASCII email address",
            ));
        }
        let (local, domain) = email.split_once('@').unwrap_or(("", ""));
        if local.is_empty() || domain.is_empty() {
            return Err(AppError::validation_field(
                "email",
                "local and domain parts must not be empty",
            ));
        }
        if full_name.is_empty() || full_name.chars().count() > 200 {
            return Err(AppError::validation_field(
                "full_name",
                "must contain 1 to 200 characters",
            ));
        }
        if !matches!(self.status.as_str(), "active" | "inactive") {
            return Err(AppError::validation_field(
                "status",
                "must be active or inactive",
            ));
        }
        Ok(Self {
            email: email.to_ascii_lowercase(),
            full_name: full_name.to_owned(),
            status: self.status,
        })
    }
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AddressInput {
    pub recipient_name: String,
    pub phone: String,
    pub address_line: String,
    pub city: String,
}

impl AddressInput {
    pub fn validate(self) -> Result<Self, AppError> {
        let fields = [
            (&self.recipient_name, "recipient_name", 1usize, 200usize),
            (&self.phone, "phone", 3, 32),
            (&self.address_line, "address_line", 1, 500),
            (&self.city, "city", 1, 100),
        ];
        for (value, field, min, max) in fields {
            let length = value.trim().chars().count();
            if !(min..=max).contains(&length) {
                return Err(AppError::validation_field(
                    field,
                    "length is outside the allowed range",
                ));
            }
        }
        Ok(Self {
            recipient_name: self.recipient_name.trim().to_owned(),
            phone: self.phone.trim().to_owned(),
            address_line: self.address_line.trim().to_owned(),
            city: self.city.trim().to_owned(),
        })
    }
}
