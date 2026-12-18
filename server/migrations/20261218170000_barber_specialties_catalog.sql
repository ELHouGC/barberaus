-- Reference catalog for the public specialties a barber may publish.
-- Profile rows keep stable specialty keys in barber_profiles.specialties.

CREATE TABLE barber_specialties (
    specialty_key TEXT PRIMARY KEY
        CHECK (specialty_key ~ '^[a-z][a-z0-9_-]*$'),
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

CREATE INDEX idx_barber_specialties_active_order
    ON barber_specialties (sort_order, specialty_key)
    WHERE is_active = TRUE;

COMMENT ON TABLE barber_specialties IS
    'Controlled catalogue of standardized barber specialties accepted on public barber profiles.';

INSERT INTO barber_specialties (specialty_key, display_name, sort_order)
VALUES
    ('haircutting', '{"en":"Haircutting","fr":"Coupe de cheveux"}'::jsonb, 1),
    ('fades_and_tapers', '{"en":"Fades and tapers","fr":"Dégradés et dégradés progressifs"}'::jsonb, 2),
    ('beard_grooming', '{"en":"Beard grooming","fr":"Entretien de la barbe"}'::jsonb, 3),
    ('hair_styling', '{"en":"Hair styling","fr":"Coiffage"}'::jsonb, 4),
    ('hair_coloring', '{"en":"Hair coloring","fr":"Coloration capillaire"}'::jsonb, 5),
    ('hair_design', '{"en":"Hair designs","fr":"Motifs capillaires"}'::jsonb, 6)
ON CONFLICT (specialty_key) DO UPDATE
SET display_name = EXCLUDED.display_name,
    is_active = TRUE,
    sort_order = EXCLUDED.sort_order,
    updated_at = NOW();

COMMENT ON COLUMN barber_profiles.specialties IS
    'Ordered specialty_key values selected from barber_specialties. Client-created profiles validate every key against the active catalogue.';
