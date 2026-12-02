-- Subscription allowance an external agent reported: an object keyed by the
-- limit's kind (five_hour, seven_day, ...).
ALTER TABLE providers ADD COLUMN plan_json TEXT;
