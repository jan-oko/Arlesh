-- Saved Tabs (Task 5eb, ADR 0023): named tab setups to reopen, shared between devices and in
-- backups. `id` is a UUID the saving window chose. The place is a node's kind and id with no foreign
-- key (a derived node has no row, and a deleted place greys the Saved Tab rather than removing it);
-- both NULL is the whole board. `setup` is a JSON object the core does not interpret. The table is
-- replicated and not journaled (it is on `undo::EXCLUDED_TABLES`), and it stays a rowid table, which
-- the change log needs.

CREATE TABLE saved_tabs (
    id         TEXT PRIMARY KEY NOT NULL,
    name       TEXT NOT NULL CHECK (trim(name) <> ''),
    place_kind TEXT,
    place_id   TEXT,
    setup      TEXT NOT NULL CHECK (json_valid(setup)),
    position   INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    CHECK ((place_kind IS NULL) = (place_id IS NULL))
);

CREATE TRIGGER change_log_saved_tabs_insert AFTER INSERT ON saved_tabs BEGIN
    INSERT INTO change_log (table_name, row_id, operation, image)
    SELECT 'saved_tabs', new.rowid, 'set', json_object('id', new.id, 'name', new.name, 'place_kind', new.place_kind, 'place_id', new.place_id, 'setup', new.setup, 'position', new.position, 'created_at', new.created_at)
      FROM change_capture WHERE id = 1 AND leased_until > CAST(strftime('%s', 'now') AS INTEGER);
END;

CREATE TRIGGER change_log_saved_tabs_update AFTER UPDATE ON saved_tabs WHEN old.rowid IS NOT new.rowid OR old.id IS NOT new.id OR old.name IS NOT new.name OR old.place_kind IS NOT new.place_kind OR old.place_id IS NOT new.place_id OR old.setup IS NOT new.setup OR old.position IS NOT new.position OR old.created_at IS NOT new.created_at BEGIN
    INSERT INTO change_log (table_name, row_id, operation, image)
    SELECT 'saved_tabs', old.rowid, 'del', NULL
      FROM change_capture WHERE id = 1 AND leased_until > CAST(strftime('%s', 'now') AS INTEGER) AND old.rowid <> new.rowid;
    INSERT INTO change_log (table_name, row_id, operation, image)
    SELECT 'saved_tabs', new.rowid, 'set', json_object('id', new.id, 'name', new.name, 'place_kind', new.place_kind, 'place_id', new.place_id, 'setup', new.setup, 'position', new.position, 'created_at', new.created_at)
      FROM change_capture WHERE id = 1 AND leased_until > CAST(strftime('%s', 'now') AS INTEGER);
END;

CREATE TRIGGER change_log_saved_tabs_delete AFTER DELETE ON saved_tabs BEGIN
    INSERT INTO change_log (table_name, row_id, operation, image)
    SELECT 'saved_tabs', old.rowid, 'del', NULL
      FROM change_capture WHERE id = 1 AND leased_until > CAST(strftime('%s', 'now') AS INTEGER);
END;
