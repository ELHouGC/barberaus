-- Initial catalog content retained from the previous server-side catalog.
-- Shared illustrations keep one stable photo_id across collections.
-- These Unsplash URLs are prototype assets and still require a production
-- licensing/asset review before they are treated as approved product content.

INSERT INTO haircut_style_collections (collection_key, display_name, sort_order)
VALUES
    ('gents', '{"en":"Gents","fr":"Hommes"}'::jsonb, 1),
    ('ladies', '{"en":"Ladies","fr":"Femmes"}'::jsonb, 2),
    ('all', '{"en":"All Styles","fr":"Tous les styles"}'::jsonb, 3)
ON CONFLICT (collection_key) DO UPDATE
SET display_name = EXCLUDED.display_name,
    sort_order = EXCLUDED.sort_order,
    is_active = TRUE,
    updated_at = NOW();

INSERT INTO haircut_style_photos (photo_id, image_url, alt_text, sort_order)
VALUES
    (
        'gents-textured-fade',
        'https://images.unsplash.com/photo-1613772884837-87ba2082e2e3?auto=format&fit=crop&w=800&q=85',
        '{"en":"Textured fade haircut","fr":"Coupe dégradée texturée"}'::jsonb,
        1
    ),
    (
        'gents-short-crop',
        'https://images.unsplash.com/photo-1578390432942-d323db577792?auto=format&fit=crop&w=800&q=85',
        '{"en":"Short crop haircut","fr":"Coupe courte crop"}'::jsonb,
        2
    ),
    (
        'gents-classic-taper',
        'https://images.unsplash.com/photo-1611420745411-ed8fee30b8fb?auto=format&fit=crop&w=800&q=85',
        '{"en":"Classic tapered haircut","fr":"Coupe classique avec dégradé progressif"}'::jsonb,
        3
    ),
    (
        'gents-clean-fade',
        'https://images.unsplash.com/photo-1486642100029-66db6e0a97e3?auto=format&fit=crop&w=800&q=85',
        '{"en":"Clean fade and beard","fr":"Dégradé net avec barbe"}'::jsonb,
        4
    ),
    (
        'gents-modern-cut',
        'https://images.unsplash.com/photo-1599351431202-1e0f0137899a?auto=format&fit=crop&w=800&q=85',
        '{"en":"Modern haircut","fr":"Coupe moderne"}'::jsonb,
        5
    ),
    (
        'gents-curly-top',
        'https://images.unsplash.com/photo-1621605815971-fbc98d665033?auto=format&fit=crop&w=800&q=85',
        '{"en":"Curly top haircut","fr":"Coupe avec dessus bouclé"}'::jsonb,
        6
    ),
    (
        'ladies-braids',
        'https://images.unsplash.com/photo-1673470907547-1c0c6a996095?auto=format&fit=crop&w=800&q=85',
        '{"en":"Braided hairstyle","fr":"Coiffure tressée"}'::jsonb,
        7
    ),
    (
        'ladies-blonde-bob',
        'https://images.unsplash.com/photo-1648157963892-fa90a04e278b?auto=format&fit=crop&w=800&q=85',
        '{"en":"Blonde bob hairstyle","fr":"Carré blond"}'::jsonb,
        8
    ),
    (
        'ladies-pixie',
        'https://images.unsplash.com/photo-1653656120465-ae4eaa59ed33?auto=format&fit=crop&w=800&q=85',
        '{"en":"Pixie hairstyle","fr":"Coupe pixie"}'::jsonb,
        9
    ),
    (
        'ladies-buzz',
        'https://images.unsplash.com/photo-1647338064753-865bc227ebb7?auto=format&fit=crop&w=800&q=85',
        '{"en":"Buzz cut hairstyle","fr":"Coupe très courte"}'::jsonb,
        10
    ),
    (
        'ladies-red-layers',
        'https://images.unsplash.com/photo-1706607599714-472e63e7f4e0?auto=format&fit=crop&w=800&q=85',
        '{"en":"Red layered hairstyle","fr":"Cheveux roux dégradés en couches"}'::jsonb,
        11
    ),
    (
        'ladies-natural-curls',
        'https://images.unsplash.com/photo-1604898419914-4d580cf22fea?auto=format&fit=crop&w=800&q=85',
        '{"en":"Natural curly hairstyle","fr":"Cheveux naturellement bouclés"}'::jsonb,
        12
    ),
    (
        'all-long-layers',
        'https://images.unsplash.com/photo-1644669236339-2aa66ff27920?auto=format&fit=crop&w=800&q=85',
        '{"en":"Long layered hairstyle inspiration","fr":"Inspiration de cheveux longs dégradés"}'::jsonb,
        13
    )
ON CONFLICT (photo_id) DO UPDATE
SET image_url = EXCLUDED.image_url,
    alt_text = EXCLUDED.alt_text,
    sort_order = EXCLUDED.sort_order,
    is_active = TRUE,
    updated_at = NOW();

INSERT INTO haircut_style_photo_collections (photo_id, collection_key, sort_order)
VALUES
    ('gents-textured-fade', 'gents', 1),
    ('gents-short-crop', 'gents', 2),
    ('gents-classic-taper', 'gents', 3),
    ('gents-clean-fade', 'gents', 4),
    ('gents-modern-cut', 'gents', 5),
    ('gents-curly-top', 'gents', 6),

    ('ladies-braids', 'ladies', 1),
    ('ladies-blonde-bob', 'ladies', 2),
    ('ladies-pixie', 'ladies', 3),
    ('ladies-buzz', 'ladies', 4),
    ('ladies-red-layers', 'ladies', 5),
    ('ladies-natural-curls', 'ladies', 6),

    ('ladies-braids', 'all', 1),
    ('gents-short-crop', 'all', 2),
    ('ladies-pixie', 'all', 3),
    ('gents-classic-taper', 'all', 4),
    ('ladies-buzz', 'all', 5),
    ('all-long-layers', 'all', 6)
ON CONFLICT (photo_id, collection_key) DO UPDATE
SET sort_order = EXCLUDED.sort_order;

INSERT INTO haircut_style_tags (tag_key, display_name)
VALUES
    ('fade', '{"en":"Fade","fr":"Dégradé"}'::jsonb),
    ('textured', '{"en":"Textured","fr":"Texturé"}'::jsonb),
    ('short', '{"en":"Short","fr":"Court"}'::jsonb),
    ('crop', '{"en":"Crop","fr":"Crop"}'::jsonb),
    ('taper', '{"en":"Taper","fr":"Dégradé progressif"}'::jsonb),
    ('classic', '{"en":"Classic","fr":"Classique"}'::jsonb),
    ('beard', '{"en":"Beard","fr":"Barbe"}'::jsonb),
    ('modern', '{"en":"Modern","fr":"Moderne"}'::jsonb),
    ('curly', '{"en":"Curly","fr":"Bouclé"}'::jsonb),
    ('volume', '{"en":"Volume","fr":"Volume"}'::jsonb),
    ('braids', '{"en":"Braids","fr":"Tresses"}'::jsonb),
    ('bob', '{"en":"Bob","fr":"Carré"}'::jsonb),
    ('color-blonde', '{"en":"Blonde","fr":"Blond"}'::jsonb),
    ('pixie', '{"en":"Pixie","fr":"Pixie"}'::jsonb),
    ('buzz', '{"en":"Buzz cut","fr":"Coupe très courte"}'::jsonb),
    ('layers', '{"en":"Layers","fr":"Dégradé en couches"}'::jsonb),
    ('color-red', '{"en":"Red","fr":"Roux"}'::jsonb),
    ('long', '{"en":"Long","fr":"Long"}'::jsonb)
ON CONFLICT (tag_key) DO UPDATE
SET display_name = EXCLUDED.display_name,
    is_active = TRUE,
    updated_at = NOW();

INSERT INTO haircut_style_photo_tags (photo_id, tag_key)
VALUES
    ('gents-textured-fade', 'fade'),
    ('gents-textured-fade', 'textured'),
    ('gents-textured-fade', 'short'),

    ('gents-short-crop', 'crop'),
    ('gents-short-crop', 'short'),

    ('gents-classic-taper', 'taper'),
    ('gents-classic-taper', 'classic'),
    ('gents-classic-taper', 'short'),

    ('gents-clean-fade', 'fade'),
    ('gents-clean-fade', 'beard'),

    ('gents-modern-cut', 'modern'),

    ('gents-curly-top', 'curly'),
    ('gents-curly-top', 'textured'),
    ('gents-curly-top', 'volume'),

    ('ladies-braids', 'braids'),

    ('ladies-blonde-bob', 'bob'),
    ('ladies-blonde-bob', 'color-blonde'),

    ('ladies-pixie', 'pixie'),
    ('ladies-pixie', 'short'),

    ('ladies-buzz', 'buzz'),
    ('ladies-buzz', 'short'),

    ('ladies-red-layers', 'layers'),
    ('ladies-red-layers', 'color-red'),

    ('ladies-natural-curls', 'curly'),
    ('ladies-natural-curls', 'volume'),

    ('all-long-layers', 'long'),
    ('all-long-layers', 'layers')
ON CONFLICT (photo_id, tag_key) DO NOTHING;
