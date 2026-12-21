-- scores テーブルへの service_role 権限付与。
-- Edge Function は service_role で接続するが、テーブル権限は
-- 別途 GRANT が必要（RLS バイパスとは別レイヤー）。

grant select, insert, delete on public.scores to service_role;
