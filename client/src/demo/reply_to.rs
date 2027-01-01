//! The demo mail that asks for replies somewhere else than its sender.

use mailrs_domain::Address;

/// The `Reply-To` of the sample `id`, when it has one.
pub(super) fn of(id: &str) -> Option<Vec<Address>> {
    (id == "parcel-1").then(|| {
        vec![Address {
            name: Some("Packet Post Support".into()),
            email: "support@packetpost.example".into(),
        }]
    })
}
