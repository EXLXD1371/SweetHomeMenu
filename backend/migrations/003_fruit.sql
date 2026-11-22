INSERT INTO categories(name) VALUES ('水果') ON CONFLICT(name) DO NOTHING;
CREATE TABLE pending_examples (name TEXT PRIMARY KEY) STRICT;
INSERT INTO pending_examples VALUES ('苹果');
