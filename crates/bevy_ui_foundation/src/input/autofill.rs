//! Platform-neutral autofill hints and grouping for text fields.
//!
//! Mirrors Flutter's `AutofillHints` and `AutofillGroup`: hints describe the
//! kind of value a field expects, so the platform can offer saved values.

use bevy::ecs::component::Component;

/// What kind of value an input field expects, for platform autofill.
///
/// Mirrors the Flutter `AutofillHints` keys that map to HTML `autocomplete`
/// tokens; [`Self::html_token`] returns the web token for each hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AutofillHint {
    /// Full birth date.
    Birthday,
    /// Day of the month of birth.
    BirthdayDay,
    /// Month of birth.
    BirthdayMonth,
    /// Year of birth.
    BirthdayYear,
    /// Two-letter ISO 3166-1-alpha-2 country code.
    CountryCode,
    /// Full country name.
    CountryName,
    /// Credit card expiry date.
    CreditCardExpirationDate,
    /// Credit card expiry month.
    CreditCardExpirationMonth,
    /// Credit card expiry year.
    CreditCardExpirationYear,
    /// Cardholder's family name as printed on the card.
    CreditCardFamilyName,
    /// Cardholder's given name as printed on the card.
    CreditCardGivenName,
    /// Cardholder's middle name as printed on the card.
    CreditCardMiddleName,
    /// Cardholder's full name as printed on the card.
    CreditCardName,
    /// Credit card number.
    CreditCardNumber,
    /// Credit card security code.
    CreditCardSecurityCode,
    /// Credit card type, such as "Visa".
    CreditCardType,
    /// Email address.
    Email,
    /// Person's family name.
    FamilyName,
    /// Complete street address identifying a location.
    FullStreetAddress,
    /// Person's gender.
    Gender,
    /// Person's given name.
    GivenName,
    /// Instant messaging protocol endpoint URL.
    Impp,
    /// Job title or role.
    JobTitle,
    /// Preferred language of the user.
    Language,
    /// Person's middle name.
    MiddleName,
    /// Person's full name.
    Name,
    /// Name prefix or title, such as "Dr.".
    NamePrefix,
    /// Name suffix, such as "Jr.".
    NameSuffix,
    /// Newly created password to save or update.
    NewPassword,
    /// Nickname or alias.
    Nickname,
    /// One-time code sent by SMS.
    OneTimeCode,
    /// Organization name associated with the contact details.
    OrganizationName,
    /// Existing account password.
    Password,
    /// Photo or image of the person, company, or address.
    Photo,
    /// Postal or ZIP code.
    PostalCode,
    /// First administrative address level, such as a state or province.
    StreetAddressLevel1,
    /// Second administrative address level, such as a city or town.
    StreetAddressLevel2,
    /// Third administrative address level.
    StreetAddressLevel3,
    /// Fourth and finest administrative address level.
    StreetAddressLevel4,
    /// First line of a street address.
    StreetAddressLine1,
    /// Second line of a street address.
    StreetAddressLine2,
    /// Third line of a street address.
    StreetAddressLine3,
    /// Complete telephone number.
    TelephoneNumber,
    /// Area code of a telephone number.
    TelephoneNumberAreaCode,
    /// Country code of a telephone number.
    TelephoneNumberCountryCode,
    /// Internal extension of a telephone number.
    TelephoneNumberExtension,
    /// Local number without country and area codes.
    TelephoneNumberLocal,
    /// First part of a split local telephone number.
    TelephoneNumberLocalPrefix,
    /// Second part of a split local telephone number.
    TelephoneNumberLocalSuffix,
    /// Telephone number without the country code.
    TelephoneNumberNational,
    /// Amount of a transaction.
    TransactionAmount,
    /// ISO 4217 currency code of a transaction.
    TransactionCurrency,
    /// Web URL.
    Url,
    /// Account username or name.
    Username,
}

impl AutofillHint {
    /// Returns the HTML `autocomplete` attribute value for this hint.
    #[must_use]
    pub const fn html_token(self) -> &'static str {
        match self {
            Self::Birthday => "bday",
            Self::BirthdayDay => "bday-day",
            Self::BirthdayMonth => "bday-month",
            Self::BirthdayYear => "bday-year",
            Self::CountryCode => "country",
            Self::CountryName => "country-name",
            Self::CreditCardExpirationDate => "cc-exp",
            Self::CreditCardExpirationMonth => "cc-exp-month",
            Self::CreditCardExpirationYear => "cc-exp-year",
            Self::CreditCardFamilyName => "cc-family-name",
            Self::CreditCardGivenName => "cc-given-name",
            Self::CreditCardMiddleName => "cc-additional-name",
            Self::CreditCardName => "cc-name",
            Self::CreditCardNumber => "cc-number",
            Self::CreditCardSecurityCode => "cc-csc",
            Self::CreditCardType => "cc-type",
            Self::Email => "email",
            Self::FamilyName => "family-name",
            Self::FullStreetAddress => "street-address",
            Self::Gender => "sex",
            Self::GivenName => "given-name",
            Self::Impp => "impp",
            Self::JobTitle => "organization-title",
            Self::Language => "language",
            Self::MiddleName => "additional-name",
            Self::Name => "name",
            Self::NamePrefix => "honorific-prefix",
            Self::NameSuffix => "honorific-suffix",
            Self::NewPassword => "new-password",
            Self::Nickname => "nickname",
            Self::OneTimeCode => "one-time-code",
            Self::OrganizationName => "organization",
            Self::Password => "current-password",
            Self::Photo => "photo",
            Self::PostalCode => "postal-code",
            Self::StreetAddressLevel1 => "address-level1",
            Self::StreetAddressLevel2 => "address-level2",
            Self::StreetAddressLevel3 => "address-level3",
            Self::StreetAddressLevel4 => "address-level4",
            Self::StreetAddressLine1 => "address-line1",
            Self::StreetAddressLine2 => "address-line2",
            Self::StreetAddressLine3 => "address-line3",
            Self::TelephoneNumber => "tel",
            Self::TelephoneNumberAreaCode => "tel-area-code",
            Self::TelephoneNumberCountryCode => "tel-country-code",
            Self::TelephoneNumberExtension => "tel-extension",
            Self::TelephoneNumberLocal => "tel-local",
            Self::TelephoneNumberLocalPrefix => "tel-local-prefix",
            Self::TelephoneNumberLocalSuffix => "tel-local-suffix",
            Self::TelephoneNumberNational => "tel-national",
            Self::TransactionAmount => "transaction-amount",
            Self::TransactionCurrency => "transaction-currency",
            Self::Url => "url",
            Self::Username => "username",
        }
    }
}

/// Autofill hints on a text field entity, or on an entity with
/// [`FormFieldState`](super::FormFieldState).
///
/// They tell the platform what kind of value the field expects so it can offer
/// saved values. The first hint is the most important. On the web this drives
/// the on-screen keyboard's `autocomplete` attribute; other platforms ignore
/// it for now (Flutter `AutofillHints`).
#[derive(Component, Debug, Default, Clone, PartialEq, Eq)]
pub struct AutofillHints(
    /// Hints in priority order, most important first.
    pub Vec<AutofillHint>,
);

/// Groups text fields that belong together, such as user name and password.
///
/// Place it on an ancestor of the fields (Flutter `AutofillGroup`) so the
/// platform can fill all of them at once. A field belongs to its nearest group.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AutofillGroup;

#[cfg(test)]
mod tests {
    use super::AutofillHint;

    #[test]
    fn html_tokens_match_the_browser_map() {
        assert_eq!(AutofillHint::Username.html_token(), "username");
        assert_eq!(AutofillHint::Password.html_token(), "current-password");
        assert_eq!(AutofillHint::NewPassword.html_token(), "new-password");
        assert_eq!(AutofillHint::Birthday.html_token(), "bday");
        assert_eq!(AutofillHint::Gender.html_token(), "sex");
        assert_eq!(AutofillHint::CountryCode.html_token(), "country");
        assert_eq!(AutofillHint::JobTitle.html_token(), "organization-title");
        assert_eq!(AutofillHint::CreditCardSecurityCode.html_token(), "cc-csc");
        assert_eq!(AutofillHint::TelephoneNumber.html_token(), "tel");
    }
}
