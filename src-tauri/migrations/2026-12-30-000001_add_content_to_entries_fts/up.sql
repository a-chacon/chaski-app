-- Index entry content in the full-text search table (rowid = entries.id).
DROP TRIGGER IF EXISTS entries_after_insert;
DROP TRIGGER IF EXISTS entries_after_update;
DROP TRIGGER IF EXISTS entries_after_delete;
DROP TABLE IF EXISTS entries_fts;

CREATE VIRTUAL TABLE entries_fts USING fts5 (
  entry_id, title, description, content, tokenize="trigram"
);

INSERT INTO entries_fts(rowid, entry_id, title, description, content)
SELECT id, id, title, description, content FROM entries;

CREATE TRIGGER entries_after_insert
AFTER INSERT ON entries
BEGIN
    INSERT INTO entries_fts (rowid, entry_id, title, description, content)
    VALUES (new.id, new.id, new.title, new.description, new.content);
END;

CREATE TRIGGER entries_after_update
AFTER UPDATE OF title, description, content ON entries
BEGIN
    UPDATE entries_fts
    SET title = new.title, description = new.description, content = new.content
    WHERE rowid = old.id;
END;

CREATE TRIGGER entries_after_delete
AFTER DELETE ON entries
BEGIN
    DELETE FROM entries_fts WHERE rowid = old.id;
END;
