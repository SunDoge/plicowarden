use super::{CipherType, CipherView};
use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct RecordField {
    pub label: &'static str,
    /// Masked fields only cross the worker boundary as labels.
    pub value: Option<String>,
}

fn protected<'a>(view: &'a CipherView) -> Vec<(&'static str, &'a str)> {
    if !view.view_password {
        return vec![];
    }
    let mut fields = Vec::new();
    let mut add = |label, value: &'a Option<String>| {
        if let Some(value) = value.as_deref().filter(|s| !s.is_empty()) {
            fields.push((label, value));
        }
    };
    match view.r#type {
        CipherType::BankAccount => {
            if let Some(v) = &view.bank_account {
                add("Account number", &v.account_number);
                add("Routing number", &v.routing_number);
                add("Branch number", &v.branch_number);
                add("IBAN", &v.iban);
                add("PIN", &v.pin);
            }
        }
        CipherType::Passport => {
            if let Some(v) = &view.passport {
                add("Passport number", &v.passport_number);
                add("National ID number", &v.national_identification_number);
            }
        }
        CipherType::DriversLicense => {
            if let Some(v) = &view.drivers_license {
                add("License number", &v.license_number);
            }
        }
        CipherType::Identity => {
            if let Some(v) = &view.identity {
                add("SSN", &v.ssn);
                add("Passport number", &v.passport_number);
                add("License number", &v.license_number);
            }
        }
        CipherType::Card => {
            if let Some(v) = &view.card {
                add("Security code", &v.code);
            }
        }
        _ => {}
    }
    fields
}

pub(super) fn copy_value<'a>(view: &'a CipherView, label: &str) -> Option<&'a str> {
    protected(view)
        .into_iter()
        .find_map(|(key, value)| (label == key).then_some(value))
}

pub(super) fn fields(view: &CipherView) -> Vec<RecordField> {
    let mut fields = Vec::new();
    let mut add = |label, value: Option<String>| {
        if let Some(value) = value.filter(|s| !s.is_empty()) {
            fields.push(RecordField {
                label,
                value: Some(value),
            });
        }
    };
    match view.r#type {
        CipherType::BankAccount => {
            if let Some(v) = &view.bank_account {
                add("Bank name", v.bank_name.clone());
                add("Name on account", v.name_on_account.clone());
                add("Account type", v.account_type.clone());
                add("SWIFT code", v.swift_code.clone());
                add("Bank phone", v.bank_contact_phone.clone());
            }
        }
        CipherType::Passport => {
            if let Some(v) = &view.passport {
                add("Surname", v.surname.clone());
                add("Given name", v.given_name.clone());
                add("Date of birth", v.date_of_birth.map(|d| d.to_string()));
                add("Sex", v.sex.clone());
                add("Place of birth", v.birth_place.clone());
                add("Nationality", v.nationality.clone());
                add("Passport type", v.passport_type.clone());
                add("Issuing country", v.issuing_country.clone());
                add("Issuing authority", v.issuing_authority.clone());
                add("Issue date", v.issue_date.map(|d| d.to_string()));
                add("Expiration date", v.expiration_date.map(|d| d.to_string()));
            }
        }
        CipherType::DriversLicense => {
            if let Some(v) = &view.drivers_license {
                add("First name", v.first_name.clone());
                add("Middle name", v.middle_name.clone());
                add("Last name", v.last_name.clone());
                add("Date of birth", v.date_of_birth.map(|d| d.to_string()));
                add("License class", v.license_class.clone());
                add("Issuing country", v.issuing_country.clone());
                add("Issuing state", v.issuing_state.clone());
                add("Issuing authority", v.issuing_authority.clone());
                add("Issue date", v.issue_date.map(|d| d.to_string()));
                add("Expiration date", v.expiration_date.map(|d| d.to_string()));
            }
        }
        _ => {}
    }
    fields.extend(
        protected(view)
            .into_iter()
            .map(|(label, _)| RecordField { label, value: None }),
    );
    fields
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn record_numbers_are_worker_only_and_respect_view_permission() {
        let mut view = super::super::writes::new_login();
        view.login = None;
        view.bank_account=Some(serde_json::from_value(serde_json::json!({"bankName":"Demo","pin":"private-pin","accountNumber":"private-account"})).unwrap());
        view.passport = Some(
            serde_json::from_value(
                serde_json::json!({"surname":"Demo","passportNumber":"private-passport"}),
            )
            .unwrap(),
        );
        view.drivers_license = Some(
            serde_json::from_value(
                serde_json::json!({"lastName":"Demo","licenseNumber":"private-license"}),
            )
            .unwrap(),
        );
        for (kind, label, expected) in [
            (CipherType::BankAccount, "PIN", "private-pin"),
            (CipherType::Passport, "Passport number", "private-passport"),
            (
                CipherType::DriversLicense,
                "License number",
                "private-license",
            ),
        ] {
            view.r#type = kind;
            view.view_password = true;
            let serialized = serde_json::to_string(&fields(&view)).unwrap();
            assert!(serialized.contains("Demo") && serialized.contains(label));
            assert!(!serialized.contains("private-"));
            assert_eq!(copy_value(&view, label), Some(expected));
            view.view_password = false;
            assert_eq!(copy_value(&view, label), None);
            assert!(fields(&view).iter().all(|f| f.value.is_some()));
        }
    }
}
