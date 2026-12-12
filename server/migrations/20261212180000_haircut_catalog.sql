-- Database-backed haircut inspiration catalog.
--
-- These tables are reference data. Client profile preferences continue to
-- persist semantic tag keys through the existing StylePreferencesUpdated event;
-- photo IDs are request/catalog identifiers only.

CREATE TABLE haircut_style_photos (
    photo_id TEXT PRIMARY KEY
        CHECK (photo_id ~ '^[a-z][a-z0-9_-]*    image_url TEXT NOT NULL CHECK (length(trim(image_url)) > 0),
    alt_text JSONB NOT NULL
        CHECK (
            jsonb_typeof(alt_text) = 'object'
            AND COALESCE(
                jsonb_typeof(alt_text->'en') = 'string'
                AND length(trim(alt_text->>'en')) > 0,
                FALSE
            )
            AND COALESCE(
                jsonb_typeof(alt_text->'fr') = 'string'
                AND length(trim(alt_text->>'fr')) > 0,
                FALSE
            )
        ),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order INTEGER NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE haircut_style_collections (
    collection_key TEXT PRIMARY KEY
        CHECK (collection_key ~ '^[a-z][a-z0-9_-]*$'),
    display_name JSONB NOT NULL
        CHECK (
            jsonb_typeof(display_name) = 'object'
            AND COALESCE(
                jsonb_typeof(display_name->'en') = 'string'
                AND length(trim(display_name->>'en')) > 0,
                FALSE
            )
            AND COALESCE(
                jsonb_typeof(display_name->'fr') = 'string'
                AND length(trim(display_name->>'fr')) > 0,
                FALSE
            )
        ),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order INTEGER NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE haircut_style_photo_collections (
    photo_id TEXT NOT NULL
        REFERENCES haircut_style_photos(photo_id) ON DELETE RESTRICT,
    collection_key TEXT NOT NULL
        REFERENCES haircut_style_collections(collection_key) ON DELETE RESTRICT,
    sort_order INTEGER NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    PRIMARY KEY (photo_id, collection_key),
    UNIQUE (collection_key, sort_order)
);

CREATE TABLE haircut_style_tags (
    tag_key TEXT PRIMARY KEY
        CHECK (tag_key ~ '^[a-z][a-z0-9_-]*$'),
    display_name JSONB
        CHECK (
            display_name IS NULL
            OR COALESCE(
                jsonb_typeof(display_name) = 'object'
                AND COALESCE(
                    jsonb_typeof(display_name->'en') = 'string'
                    AND length(trim(display_name->>'en')) > 0,
                    FALSE
                )
                AND COALESCE(
                    jsonb_typeof(display_name->'fr') = 'string'
                    AND length(trim(display_name->>'fr')) > 0,
                    FALSE
                ),
                FALSE
            )
        ),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE haircut_style_photo_tags (
    photo_id TEXT NOT NULL
        REFERENCES haircut_style_photos(photo_id) ON DELETE RESTRICT,
    tag_key TEXT NOT NULL
        REFERENCES haircut_style_tags(tag_key) ON DELETE RESTRICT,
    PRIMARY KEY (photo_id, tag_key)
);

CREATE INDEX idx_haircut_style_photos_active_order
    ON haircut_style_photos (sort_order, photo_id)
    WHERE is_active = TRUE;

CREATE INDEX idx_haircut_style_collections_active_order
    ON haircut_style_collections (sort_order, collection_key)
    WHERE is_active = TRUE;

CREATE INDEX idx_haircut_style_photo_collections_order
    ON haircut_style_photo_collections (collection_key, sort_order, photo_id);

CREATE INDEX idx_haircut_style_photo_tags_tag
    ON haircut_style_photo_tags (tag_key, photo_id);
),
    image_url TEXT NOT NULL CHECK (length(trim(image_url)) > 0),
    alt_text JSONB NOT NULL
        CHECK (
            jsonb_typeof(alt_text) = 'object'
            AND COALESCE(
                jsonb_typeof(alt_text->'en') = 'string'
                AND length(trim(alt_text->>'en')) > 0,
                FALSE
            )
            AND COALESCE(
                jsonb_typeof(alt_text->'fr') = 'string'
                AND length(trim(alt_text->>'fr')) > 0,
                FALSE
            )
        ),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order INTEGER NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE haircut_style_collections (
    collection_key TEXT PRIMARY KEY
        CHECK (collection_key ~ '^[a-z][a-z0-9_-]*$'),
    display_name JSONB NOT NULL
        CHECK (
            jsonb_typeof(display_name) = 'object'
            AND COALESCE(
                jsonb_typeof(display_name->'en') = 'string'
                AND length(trim(display_name->>'en')) > 0,
                FALSE
            )
            AND COALESCE(
                jsonb_typeof(display_name->'fr') = 'string'
                AND length(trim(display_name->>'fr')) > 0,
                FALSE
            )
        ),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order INTEGER NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE haircut_style_photo_collections (
    photo_id TEXT NOT NULL
        REFERENCES haircut_style_photos(photo_id) ON DELETE RESTRICT,
    collection_key TEXT NOT NULL
        REFERENCES haircut_style_collections(collection_key) ON DELETE RESTRICT,
    sort_order INTEGER NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    PRIMARY KEY (photo_id, collection_key),
    UNIQUE (collection_key, sort_order)
);

CREATE TABLE haircut_style_tags (
    tag_key TEXT PRIMARY KEY
        CHECK (tag_key ~ '^[a-z][a-z0-9_-]*$'),
    display_name JSONB
        CHECK (
            display_name IS NULL
            OR COALESCE(
                jsonb_typeof(display_name) = 'object'
                AND COALESCE(
                    jsonb_typeof(display_name->'en') = 'string'
                    AND length(trim(display_name->>'en')) > 0,
                    FALSE
                )
                AND COALESCE(
                    jsonb_typeof(display_name->'fr') = 'string'
                    AND length(trim(display_name->>'fr')) > 0,
                    FALSE
                ),
                FALSE
            )
        ),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE haircut_style_photo_tags (
    photo_id TEXT NOT NULL
        REFERENCES haircut_style_photos(photo_id) ON DELETE RESTRICT,
    tag_key TEXT NOT NULL
        REFERENCES haircut_style_tags(tag_key) ON DELETE RESTRICT,
    PRIMARY KEY (photo_id, tag_key)
);

CREATE INDEX idx_haircut_style_photos_active_order
    ON haircut_style_photos (sort_order, photo_id)
    WHERE is_active = TRUE;

CREATE INDEX idx_haircut_style_collections_active_order
    ON haircut_style_collections (sort_order, collection_key)
    WHERE is_active = TRUE;

CREATE INDEX idx_haircut_style_photo_collections_order
    ON haircut_style_photo_collections (collection_key, sort_order, photo_id);

CREATE INDEX idx_haircut_style_photo_tags_tag
    ON haircut_style_photo_tags (tag_key, photo_id);
