//! The first segment of every MQTT topic this bridge uses, and the id of its
//! own device in Home Assistant.
//!
//! The default, `gv2mqtt`, is what every topic has always started with. A
//! second bridge on the same broker, for example one signed in to another
//! Govee account, needs a different prefix: with the same one, the two share
//! `gv2mqtt/availability`, and either bridge going offline makes every entity
//! of both unavailable.
//!
//! Topics are still written with `gv2mqtt/` in the source, in route patterns
//! and `format!` literals, so the route inventory tests keep reading them.
//! They pass through [`mqtt_topic`] where they are built, which swaps in the
//! configured prefix.
//!
//! Only the bridge's own ids change with the prefix: its device, the Purge
//! Caches button and the one-click scenes. A device's entities keep their
//! `gv2mqtt-<device id>` ids, which are already unique per device, so their
//! history in Home Assistant survives a prefix change.

use std::sync::OnceLock;

pub const DEFAULT_TOPIC_PREFIX: &str = "gv2mqtt";

static TOPIC_PREFIX: OnceLock<String> = OnceLock::new();

/// The configured prefix, or the default before one is set
pub fn topic_prefix() -> &'static str {
    TOPIC_PREFIX
        .get()
        .map(String::as_str)
        .unwrap_or(DEFAULT_TOPIC_PREFIX)
}

/// Set the prefix once, at startup, before any topic is built.
pub fn set_topic_prefix(prefix: String) -> anyhow::Result<()> {
    if let Err(prefix) = TOPIC_PREFIX.set(prefix) {
        anyhow::ensure!(
            prefix == topic_prefix(),
            "the MQTT topic prefix is already set to {:?}",
            topic_prefix()
        );
    }
    Ok(())
}

/// A blank value means the default. Only letters, digits and `_` are taken:
/// `/`, `+` and `#` would break topics, and a `-` would let the bridge's own
/// device id look like a device's `gv2mqtt-<id>` one.
pub fn normalize_topic_prefix(prefix: Option<&str>) -> anyhow::Result<String> {
    let prefix = prefix.unwrap_or_default().trim();
    if prefix.is_empty() {
        return Ok(DEFAULT_TOPIC_PREFIX.to_string());
    }
    anyhow::ensure!(
        prefix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "the MQTT topic prefix {prefix:?} may only contain letters, digits and '_'"
    );
    Ok(prefix.to_string())
}

/// `topic`, written with the default `gv2mqtt/` first segment, with the
/// configured prefix in its place
pub fn mqtt_topic(topic: impl Into<String>) -> String {
    with_prefix(topic.into(), topic_prefix())
}

fn with_prefix(topic: String, prefix: &str) -> String {
    if prefix == DEFAULT_TOPIC_PREFIX {
        return topic;
    }
    match topic.strip_prefix(DEFAULT_TOPIC_PREFIX) {
        Some(rest) if rest.starts_with('/') => format!("{prefix}{rest}"),
        _ => topic,
    }
}

/// The Home Assistant identifier of the bridge's own device
pub fn bridge_device_id() -> String {
    topic_prefix().to_string()
}

/// `unique_id` of an entity on the bridge's own device. With the default
/// prefix it is unchanged; with another, the prefix goes in front, so two
/// bridges do not both claim `global-purge-caches`.
pub fn bridge_unique_id(unique_id: String) -> String {
    if topic_prefix() == DEFAULT_TOPIC_PREFIX {
        unique_id
    } else {
        format!("{}-{unique_id}", topic_prefix())
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn the_default_prefix_leaves_topics_alone() {
        for topic in ["gv2mqtt/availability", "gv2mqtt/light/AABB/command"] {
            assert_eq!(with_prefix(topic.to_string(), DEFAULT_TOPIC_PREFIX), topic);
        }
    }

    #[test]
    fn another_prefix_replaces_only_the_first_segment() {
        assert_eq!(
            with_prefix("gv2mqtt/availability".to_string(), "gv2mqtt_b"),
            "gv2mqtt_b/availability"
        );
        assert_eq!(
            with_prefix("gv2mqtt/light/:id/command".to_string(), "second"),
            "second/light/:id/command"
        );
        assert_eq!(
            with_prefix(
                "gv2mqtt/sensor/sensor-AA-gv2mqtt-status/state".to_string(),
                "b"
            ),
            "b/sensor/sensor-AA-gv2mqtt-status/state"
        );
    }

    #[test]
    fn other_topics_are_left_alone() {
        for topic in [
            "homeassistant/status",
            "gv2mqttx/a",
            "gv2mqtt",
            "x/gv2mqtt/a",
        ] {
            assert_eq!(with_prefix(topic.to_string(), "b"), topic);
        }
    }

    #[test]
    fn prefixes_are_validated() {
        assert_eq!(normalize_topic_prefix(None).unwrap(), "gv2mqtt");
        assert_eq!(normalize_topic_prefix(Some("  ")).unwrap(), "gv2mqtt");
        assert_eq!(
            normalize_topic_prefix(Some(" gv2mqtt_2 ")).unwrap(),
            "gv2mqtt_2"
        );
        for bad in ["a/b", "a+", "#", "gv2mqtt-b", "a b", "ü"] {
            assert!(normalize_topic_prefix(Some(bad)).is_err(), "{bad}");
        }
    }
}
