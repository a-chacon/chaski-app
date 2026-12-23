-- Only the token is used after logging in. Overwrite the old values instead of leaving them in the file.
PRAGMA secure_delete = ON;
ALTER TABLE accounts DROP COLUMN credentials;
