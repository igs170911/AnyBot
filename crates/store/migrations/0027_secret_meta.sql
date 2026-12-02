-- Login, card and contact secrets keep their sensitive fields sealed as one
-- JSON payload; the parts a list may show (sites, user name, card brand, last
-- four digits, expiry) live here in the clear. Old rows get an empty object.
ALTER TABLE secrets ADD COLUMN meta_json TEXT NOT NULL DEFAULT '{}';
