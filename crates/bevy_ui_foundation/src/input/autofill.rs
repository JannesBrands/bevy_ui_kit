//! Platform-neutral autofill hints and grouping for text fields.
//!
//! Mirrors Flutter's `AutofillHints` and `AutofillGroup`: hints describe the
//! kind of value a field expects, so the platform can offer saved values.

use super::forms::FormFieldState;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Changed, Or, With};
use bevy::ecs::schedule::SystemSet;
use bevy::ecs::system::{Commands, Query};
use std::fmt;

/// The real text of an obscured field with [`AutofillHints`].
///
/// Sits on the same entity as the hints. The native editor holds only mask
/// characters, but a password manager must save the real text; the kits keep
/// this component in step with their field states.
#[derive(Component, Clone, PartialEq, Eq)]
pub struct AutofillSecret(String);

impl fmt::Debug for AutofillSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AutofillSecret").finish_non_exhaustive()
    }
}

impl AutofillSecret {
    /// Creates a secret holding `text`.
    #[must_use]
    pub const fn new(text: String) -> Self {
        Self(text)
    }

    /// Returns the real text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }
}

/// The `PostUpdate` systems that write [`AutofillSecret`].
///
/// They run after the edits of the native editors reached the state of the
/// fields.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AutofillSystems;

/// Inserts, updates or removes [`AutofillSecret`] on `entity`.
///
/// Leaves the component unchanged when `secret` equals the current text.
pub fn sync_autofill_secret(
    commands: &mut Commands<'_, '_>,
    entity: Entity,
    current: Option<Mut<'_, AutofillSecret>>,
    secret: Option<&str>,
) {
    match (current, secret) {
        (Some(mut current), Some(secret)) => {
            if current.text() != secret {
                secret.clone_into(&mut current.0);
            }
        }
        (None, Some(secret)) => {
            commands
                .entity(entity)
                .insert(AutofillSecret::new(secret.to_owned()));
        }
        (Some(_), None) => {
            commands.entity(entity).remove::<AutofillSecret>();
        }
        (None, None) => {}
    }
}

/// Keeps [`AutofillSecret`] in step with masked [`FormFieldState`] fields.
pub(super) fn sync_form_field_autofill_secrets(
    mut commands: Commands,
    mut fields: Query<
        (Entity, &FormFieldState, Option<Mut<'_, AutofillSecret>>),
        (
            With<AutofillHints>,
            Or<(Changed<FormFieldState>, Changed<AutofillHints>)>,
        ),
    >,
) {
    for (entity, field, current) in &mut fields {
        let secret = field.masked.then_some(field.value.as_str());
        sync_autofill_secret(&mut commands, entity, current, secret);
    }
}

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
/// saved values. The first hint is the most important. On the web it becomes
/// the `autocomplete` attribute of a hidden element, so the browser offers
/// saved values with its on-screen keyboard. This works while the user works
/// by touch. Other platforms ignore the hints for now (Flutter
/// `AutofillHints`).
#[derive(Component, Debug, Default, Clone, PartialEq, Eq)]
pub struct AutofillHints(
    /// Hints in priority order, most important first.
    pub Vec<AutofillHint>,
);

/// Groups text fields that belong together, such as user name and password.
///
/// Place it on an ancestor of the fields (Flutter `AutofillGroup`). On the web,
/// the browser then fills all fields of the group at once, and offers to save
/// their values when the group is despawned. A field belongs to its nearest
/// group; a field without one is a group of its own.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AutofillGroup;

#[cfg(test)]
mod tests {
    use super::{AutofillHint, AutofillHints, AutofillSecret};
    use crate::input::{AppInteractionUiExt, FormFieldState};
    use bevy::app::App;
    use bevy::ecs::change_detection::DetectChanges as _;
    use bevy::prelude::MinimalPlugins;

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

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing fixture entity is a test-setup failure"
    )]
    fn a_masked_field_with_hints_publishes_its_secret() {
        let mut app = App::new();
        let _ = app
            .add_plugins(MinimalPlugins)
            .register_interaction_primitives();
        let owner = app
            .world_mut()
            .spawn((
                FormFieldState::new("password", "").masked(true),
                AutofillHints(vec![AutofillHint::Password]),
            ))
            .id();
        let plain = app
            .world_mut()
            .spawn(FormFieldState::new("plain", "").masked(true))
            .id();
        app.update();
        assert_eq!(
            app.world()
                .get::<AutofillSecret>(owner)
                .map(AutofillSecret::text),
            Some("")
        );
        assert!(app.world().get::<AutofillSecret>(plain).is_none());

        app.world_mut()
            .get_mut::<FormFieldState>(owner)
            .expect("field")
            .set_value("hunter2");
        app.update();
        let secret = app
            .world()
            .entity(owner)
            .get_ref::<AutofillSecret>()
            .expect("secret");
        assert_eq!(secret.text(), "hunter2");
        assert!(
            !format!("{secret:?}").contains("hunter2"),
            "Debug must never print the secret"
        );
        let changed = secret.last_changed();
        app.world_mut()
            .get_mut::<FormFieldState>(owner)
            .expect("field")
            .cursor_char = 0;
        app.update();
        assert_eq!(
            app.world()
                .entity(owner)
                .get_ref::<AutofillSecret>()
                .expect("secret")
                .last_changed(),
            changed,
            "an unchanged value does not mark the component changed"
        );

        app.world_mut()
            .get_mut::<FormFieldState>(owner)
            .expect("field")
            .masked = false;
        app.update();
        assert!(app.world().get::<AutofillSecret>(owner).is_none());
    }
}
