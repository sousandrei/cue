INSERT INTO songs (id, title, artist, album, filename, source_url, tags)
VALUES (?, ?, ?, ?, ?, ?, ?)
ON CONFLICT(id) DO UPDATE SET
    filename = excluded.filename,
    source_url = excluded.source_url;
