ALTER TABLE feeds ADD COLUMN fetch_full_content INTEGER NOT NULL DEFAULT 0;

-- When the text was downloaded from the website. NULL: it is what the feed sent.
ALTER TABLE entries ADD COLUMN full_content_at TIMESTAMP;
