-- The date the provider gave a message when it was in the future; `date` is then when it arrived.
ALTER TABLE messages ADD COLUMN claimed_date TIMESTAMPTZ;
