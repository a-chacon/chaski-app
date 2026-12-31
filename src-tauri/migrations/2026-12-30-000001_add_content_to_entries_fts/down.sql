DROP TRIGGER IF EXISTS entries_after_insert;
DROP TRIGGER IF EXISTS entries_after_update;
DROP TRIGGER IF EXISTS entries_after_delete;
DROP TABLE IF EXISTS entries_fts;

CREATE VIRTUAL TABLE entries_fts USING fts5 (
  entry_id, title, description, tokenize="trigram"
);

INSERT INTO entries_fts(rowid, entry_id, title, description)
SELECT id, id, title, description FROM entries;

CREATE TRIGGER entries_after_insert
AFTER INSERT ON entries
BEGIN
    INSERT INTO entries_fts (rowid, entry_id, title, description)
    VALUES (new.id, new.id, new.title, new.description);
END;

CREATE TRIGGER entries_after_update
AFTER UPDATE OF title, description ON entries
BEGIN
    UPDATE entries_fts
    SET title = new.title, description = new.description
    WHERE rowid = old.id;
END;

CREATE TRIGGER entries_after_delete
AFTER DELETE ON entries
BEGIN
    DELETE FROM entries_fts WHERE rowid = old.id;
END;
