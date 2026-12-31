-- Dijalankan sekali pada proyek Supabase sebelum backend pertama kali start.
-- Ganti <PASSWORD-ACAK> dan jangan commit nilai aslinya.
CREATE ROLE nirnama_app LOGIN PASSWORD '<PASSWORD-ACAK>';
GRANT nirnama_app TO postgres;

-- Skema privat: tidak dipublikasikan oleh Data API Supabase.
CREATE SCHEMA nirnama AUTHORIZATION nirnama_app;
REVOKE ALL ON SCHEMA nirnama FROM PUBLIC;
ALTER ROLE nirnama_app SET search_path = nirnama;

-- Foto produk: publik untuk dibaca. Tidak ada policy tulis, sehingga hanya
-- service role (dipakai backend) yang dapat mengunggah atau menghapus.
INSERT INTO storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
VALUES ('product-images', 'product-images', true, 3145728,
        ARRAY['image/jpeg', 'image/png', 'image/webp'])
ON CONFLICT (id) DO NOTHING;
