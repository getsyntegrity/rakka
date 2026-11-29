// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/util/ErrorMessages.scala (Apache-2.0).
//! `ErrorMessages` (AC-UTIL-016.17): the texts that one module writes and another recognises.

/// How the message of the `ConfigurationException` starts when the configuration asks to deploy remotely something that can
/// only be local. Pekko writes it in the remoting provider and recognises it in the Typed adapter.
pub const REMOTE_DEPLOYMENT_CONFIG_ERROR_PREFIX: &str = "configuration requested remote deployment";

#[cfg(test)]
mod tests {
    use super::*;

    /// ErrorMessages.scala:20. A provider that does remoting starts its `ConfigurationException` with this text and the Typed
    /// adapter recognises that failure by the prefix, so the text itself is the contract.
    #[test]
    fn the_prefix_of_a_remote_deployment_refusal_is_the_text_pekko_matches_on() {
        assert_eq!(
            REMOTE_DEPLOYMENT_CONFIG_ERROR_PREFIX,
            "configuration requested remote deployment"
        );
    }
}
