CREATE TABLE admins (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    email         text NOT NULL UNIQUE,
    password_hash text NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE sessions (
    token_hash bytea PRIMARY KEY,
    admin_id   uuid NOT NULL REFERENCES admins(id) ON DELETE CASCADE,
    expires_at timestamptz NOT NULL
);
CREATE INDEX sessions_expires_idx ON sessions(expires_at);

CREATE TABLE categories (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name       text NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    slug       text NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE products (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    category_id uuid REFERENCES categories(id) ON DELETE SET NULL,
    name        text NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    slug        text NOT NULL UNIQUE,
    description text NOT NULL DEFAULT '',
    price       bigint NOT NULL CHECK (price >= 0),
    stock       integer NOT NULL DEFAULT 0 CHECK (stock >= 0),
    image_url   text NOT NULL DEFAULT '',
    toco_url    text NOT NULL DEFAULT '',
    published   boolean NOT NULL DEFAULT false,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX products_category_idx ON products(category_id);
CREATE INDEX products_published_idx ON products(published, created_at DESC);

CREATE TABLE settings (
    key   text PRIMARY KEY,
    value text NOT NULL DEFAULT ''
);
INSERT INTO settings (key, value) VALUES
    ('store_name', 'NIRNAMA STORE'),
    ('tagline', 'Computer Parts & Electronics'),
    ('description', ''),
    ('whatsapp_number', ''),
    ('whatsapp_message', 'Halo, saya tertarik dengan produk {produk} ({harga}). Apakah masih tersedia?'),
    ('facebook_url', ''),
    ('address', ''),
    ('opening_hours', ''),
    ('email', ''),
    ('announcement', '');

-- Tutup seluruh tabel dari Data API Supabase (anon/authenticated).
-- Tanpa policy, RLS menolak semua akses; backend memakai peran pemilik tabel.
ALTER TABLE admins     ENABLE ROW LEVEL SECURITY;
ALTER TABLE sessions   ENABLE ROW LEVEL SECURITY;
ALTER TABLE categories ENABLE ROW LEVEL SECURITY;
ALTER TABLE products   ENABLE ROW LEVEL SECURITY;
ALTER TABLE settings   ENABLE ROW LEVEL SECURITY;
