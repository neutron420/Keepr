use proptest::prelude::*;
use vault_common::SecretString;
use vault_core::env_parser::EnvParser;
use vault_crypto::RecoverySecret;

proptest! {
    #[test]
    fn prop_recovery_code_roundtrip(raw_bytes in proptest::array::uniform32(any::<u8>())) {
        let secret = RecoverySecret::from_bytes(raw_bytes);
        let code = secret.to_formatted_code();

        let recovered = RecoverySecret::from_formatted_code(&code).unwrap();
        prop_assert_eq!(secret.as_bytes(), recovered.as_bytes());
    }

    #[test]
    fn prop_env_roundtrip(
        key in "[A-Z][A-Z0-9_]{1,30}",
        val in "[a-zA-Z0-9 _=!@#$%^&*()-+]{0,50}"
    ) {
        let items = vec![(key.clone(), SecretString::from(val.as_str()))];
        let serialized = EnvParser::serialize(&items);
        let parsed = EnvParser::parse(&serialized).unwrap();

        prop_assert_eq!(parsed.len(), 1);
        prop_assert_eq!(&parsed[0].0, &key);
        prop_assert_eq!(parsed[0].1.expose_secret(), val.as_str());
    }
}
