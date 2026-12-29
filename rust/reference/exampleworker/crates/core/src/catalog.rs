use crate::{Version, WidgetChange, WidgetEvent, WidgetName};

/// What the catalog knows about one widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Version of the newest change that was applied.
    pub version: Version,
    /// Name, or `None` after a deletion. The entry stays, so that an older
    /// event cannot create the widget again.
    pub name: Option<WidgetName>,
}

/// Effect of an event on the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// A newer change was applied already, so this one changes nothing.
    Stale,
    /// Store this entry and announce the change to other services.
    Store(Entry, Announcement),
}

/// Fact that other services learn about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Announcement {
    /// The catalog lists the widget now, with this name.
    Added(WidgetName),
    /// The catalog lists the widget no more.
    Removed,
}

/// The event breaks a rule that needs stored state to check. Trying again
/// cannot help.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a deleted widget cannot be created again")]
pub struct Rejected;

/// Decides what an event does to the stored entry.
///
/// A delayed retry can arrive after newer events of the same widget. The
/// version decides which one wins, not the order of arrival.
///
/// # Errors
///
/// Returns [`Rejected`] when a newer event creates a deleted widget.
pub fn decide(current: Option<&Entry>, event: &WidgetEvent) -> Result<Decision, Rejected> {
    if current.is_some_and(|entry| entry.version >= event.version) {
        return Ok(Decision::Stale);
    }
    let deleted = current.is_some_and(|entry| entry.name.is_none());
    let (name, announcement) = match &event.change {
        WidgetChange::Created(_) if deleted => return Err(Rejected),
        WidgetChange::Created(name) => (Some(name.clone()), Announcement::Added(name.clone())),
        WidgetChange::Deleted => (None, Announcement::Removed),
    };
    let version = event.version;
    Ok(Decision::Store(Entry { version, name }, announcement))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EventKey, WidgetKey};

    fn event(version: i64, name: Option<&str>) -> WidgetEvent {
        WidgetEvent {
            key: EventKey::parse("/widgets", "e1").unwrap(),
            widget: WidgetKey::parse("t1", "w1").unwrap(),
            version: Version::parse(version).unwrap(),
            change: name.map_or(WidgetChange::Deleted, |name| {
                WidgetChange::Created(WidgetName::parse(name).unwrap())
            }),
        }
    }

    fn apply(current: Option<&Entry>, event: &WidgetEvent) -> Entry {
        match decide(current, event) {
            Ok(Decision::Store(entry, _)) => entry,
            other => panic!("expected a stored entry: {other:?}"),
        }
    }

    #[test]
    fn a_late_event_does_not_restore_an_old_state() {
        let deleted = apply(None, &event(2, None));
        let late = decide(Some(&deleted), &event(1, Some("One")));
        assert_eq!(late, Ok(Decision::Stale));
        let again = decide(Some(&deleted), &event(2, None));
        assert_eq!(again, Ok(Decision::Stale));
    }

    #[test]
    fn a_deleted_widget_cannot_be_created_again() {
        let deleted = apply(Some(&apply(None, &event(1, Some("One")))), &event(2, None));
        assert_eq!(
            decide(Some(&deleted), &event(3, Some("New"))),
            Err(Rejected)
        );
    }
}
