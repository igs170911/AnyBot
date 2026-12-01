-- What the last test of an external agent found: ok, missing, login or error.
ALTER TABLE providers ADD COLUMN test_state TEXT;
