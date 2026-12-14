-- One-time bundled catalog initialization, independent of recipe identities.
CREATE TABLE installed_catalogs (
    name TEXT PRIMARY KEY NOT NULL CHECK(valid_label(name))
) STRICT;
