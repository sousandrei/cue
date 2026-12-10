UPDATE songs SET
    title = COALESCE(?1, title),
    artist = COALESCE(?2, artist),
    album = CASE WHEN ?3 IS NULL THEN album ELSE NULLIF(?3, '') END
WHERE id = ?4
RETURNING id, title, artist, album, filename, source_url, tags;
