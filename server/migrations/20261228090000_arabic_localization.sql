-- Add Arabic labels to the existing database-backed reference catalogs.
-- Stable keys and profile events remain language-independent.
--
-- This is a forward-only migration. Historical migrations and catalog keys
-- are deliberately left unchanged.
--
-- Remove the previous validation constraints first. Existing catalog rows do
-- not have Arabic labels yet, so the data backfill must happen before the new
-- three-locale constraints are validated.

ALTER TABLE haircut_style_photos
    DROP CONSTRAINT IF EXISTS haircut_style_photos_alt_text_check;

ALTER TABLE haircut_style_collections
    DROP CONSTRAINT IF EXISTS haircut_style_collections_display_name_check;

ALTER TABLE haircut_style_tags
    DROP CONSTRAINT IF EXISTS haircut_style_tags_display_name_check;

ALTER TABLE barber_specialties
    DROP CONSTRAINT IF EXISTS barber_specialties_display_name_check;

UPDATE haircut_style_collections
SET display_name = jsonb_set(
    display_name,
    '{ar}',
    to_jsonb(
        CASE collection_key
            WHEN 'gents' THEN 'رجالي'
            WHEN 'ladies' THEN 'نسائي'
            WHEN 'all' THEN 'جميع القصّات'
        END
    ),
    TRUE
),
updated_at = NOW()
WHERE collection_key IN ('gents', 'ladies', 'all');

UPDATE haircut_style_photos
SET alt_text = jsonb_set(
    alt_text,
    '{ar}',
    to_jsonb(
        CASE photo_id
            WHEN 'gents-textured-fade' THEN 'قصة شعر بتدرّج جانبي وملمس كثيف في الأعلى'
            WHEN 'gents-short-crop' THEN 'قصة شعر قصيرة بأسلوب كروب'
            WHEN 'gents-classic-taper' THEN 'قصة كلاسيكية بتدرّج تدريجي'
            WHEN 'gents-clean-fade' THEN 'تدرّج جانبي مرتب مع لحية'
            WHEN 'gents-modern-cut' THEN 'قصة شعر عصرية'
            WHEN 'gents-curly-top' THEN 'شعر مجعّد وكثيف من الأعلى'
            WHEN 'ladies-braids' THEN 'تسريحة شعر بالضفائر'
            WHEN 'ladies-blonde-bob' THEN 'قصة كاريه للشعر الأشقر'
            WHEN 'ladies-pixie' THEN 'قصة بيكسي قصيرة'
            WHEN 'ladies-buzz' THEN 'قصة شعر قصيرة جداً'
            WHEN 'ladies-red-layers' THEN 'شعر أحمر بطبقات متدرجة'
            WHEN 'ladies-natural-curls' THEN 'تسريحة شعر بتجعيدات طبيعية'
            WHEN 'all-long-layers' THEN 'إلهام لتسريحة شعر طويلة بطبقات'
        END
    ),
    TRUE
),
updated_at = NOW()
WHERE photo_id IN (
    'gents-textured-fade',
    'gents-short-crop',
    'gents-classic-taper',
    'gents-clean-fade',
    'gents-modern-cut',
    'gents-curly-top',
    'ladies-braids',
    'ladies-blonde-bob',
    'ladies-pixie',
    'ladies-buzz',
    'ladies-red-layers',
    'ladies-natural-curls',
    'all-long-layers'
);

UPDATE haircut_style_tags
SET display_name = jsonb_set(
    display_name,
    '{ar}',
    to_jsonb(
        CASE tag_key
            WHEN 'fade' THEN 'تدرّج'
            WHEN 'textured' THEN 'ملمس كثيف'
            WHEN 'short' THEN 'قصير'
            WHEN 'crop' THEN 'كروب'
            WHEN 'taper' THEN 'تدرّج تدريجي'
            WHEN 'classic' THEN 'كلاسيكي'
            WHEN 'beard' THEN 'لحية'
            WHEN 'modern' THEN 'عصري'
            WHEN 'curly' THEN 'مجعّد'
            WHEN 'volume' THEN 'كثافة'
            WHEN 'braids' THEN 'ضفائر'
            WHEN 'bob' THEN 'كاريه'
            WHEN 'color-blonde' THEN 'أشقر'
            WHEN 'pixie' THEN 'بيكسي'
            WHEN 'buzz' THEN 'قصير جداً'
            WHEN 'layers' THEN 'طبقات'
            WHEN 'color-red' THEN 'أحمر'
            WHEN 'long' THEN 'طويل'
        END
    ),
    TRUE
),
updated_at = NOW()
WHERE tag_key IN (
    'fade', 'textured', 'short', 'crop', 'taper', 'classic', 'beard',
    'modern', 'curly', 'volume', 'braids', 'bob', 'color-blonde',
    'pixie', 'buzz', 'layers', 'color-red', 'long'
)
AND display_name IS NOT NULL;

UPDATE barber_specialties
SET display_name = jsonb_set(
    display_name,
    '{ar}',
    to_jsonb(
        CASE specialty_key
            WHEN 'haircutting' THEN 'قص الشعر'
            WHEN 'fades_and_tapers' THEN 'التدرّجات والتدرّج التدريجي'
            WHEN 'beard_grooming' THEN 'العناية باللحية'
            WHEN 'hair_styling' THEN 'تصفيف الشعر'
            WHEN 'hair_coloring' THEN 'صبغ الشعر'
            WHEN 'hair_design' THEN 'نقوش الشعر'
        END
    ),
    TRUE
),
updated_at = NOW()
WHERE specialty_key IN (
    'haircutting',
    'fades_and_tapers',
    'beard_grooming',
    'hair_styling',
    'hair_coloring',
    'hair_design'
);

-- Validate all supported locale values after the existing catalog is backfilled.
ALTER TABLE haircut_style_photos
    ADD CONSTRAINT haircut_style_photos_alt_text_localized_check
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
            AND COALESCE(
                jsonb_typeof(alt_text->'ar') = 'string'
                AND length(trim(alt_text->>'ar')) > 0,
                FALSE
            )
        );

ALTER TABLE haircut_style_collections
    ADD CONSTRAINT haircut_style_collections_display_name_localized_check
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
            AND COALESCE(
                jsonb_typeof(display_name->'ar') = 'string'
                AND length(trim(display_name->>'ar')) > 0,
                FALSE
            )
        );

ALTER TABLE haircut_style_tags
    ADD CONSTRAINT haircut_style_tags_display_name_localized_check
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
                )
                AND COALESCE(
                    jsonb_typeof(display_name->'ar') = 'string'
                    AND length(trim(display_name->>'ar')) > 0,
                    FALSE
                ),
                FALSE
            )
        );

ALTER TABLE barber_specialties
    ADD CONSTRAINT barber_specialties_display_name_localized_check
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
            AND COALESCE(
                jsonb_typeof(display_name->'ar') = 'string'
                AND length(trim(display_name->>'ar')) > 0,
                FALSE
            )
        );
