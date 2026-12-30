-- Host Live — tabel laporan live (project UNITOOLS: iyraamxkrygtzsqkvnqz).
-- Akses frontend lewat PostgREST anon + header x-write-token (pola retur-track/latch).
-- RLS aktif: baca/tulis hanya dengan kunci tim; tidak ada policy DELETE.

create or replace function public.hl_valid_metrics(m jsonb)
returns boolean
language plpgsql
immutable
set search_path = ''
as $$
declare
  k text;
  v jsonb;
begin
  if m is null then return true; end if;
  if jsonb_typeof(m) <> 'object' then return false; end if;
  if not (m ? 'viewers') or jsonb_typeof(m->'viewers') <> 'number' then return false; end if;
  for k, v in select key, value from jsonb_each(m) loop
    if k not in ('viewers','likes','comments','shares','followers','units','sales') then return false; end if;
    if v = 'null'::jsonb then continue; end if;
    if jsonb_typeof(v) <> 'number' then return false; end if;
    if (v::text)::numeric < 0 or (v::text)::numeric > 999999999999
       or trunc((v::text)::numeric) <> (v::text)::numeric then
      return false;
    end if;
  end loop;
  return true;
end $$;

revoke all on function public.hl_valid_metrics(jsonb) from public;
grant execute on function public.hl_valid_metrics(jsonb) to anon, authenticated;

create table public.hl_reports (
  id uuid primary key default gen_random_uuid(),
  host text not null check (host in ('Chika','Allyssa')),
  date date not null,
  start time(0) not null check (extract(second from start) = 0),
  duration_seconds integer not null check (duration_seconds between 1 and 86400),
  tiktok jsonb constraint hl_tiktok_valid check (public.hl_valid_metrics(tiktok)),
  shopee jsonb constraint hl_shopee_valid check (public.hl_valid_metrics(shopee)),
  feedback text not null default '' check (char_length(feedback) <= 4000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint hl_report_has_platform check (tiktok is not null or shopee is not null),
  constraint hl_no_duplicate_session unique (host, date, start)
);

create index hl_reports_date on public.hl_reports (date desc, start desc);

create or replace function public.hl_guard_update()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
  if new.id <> old.id or new.created_at <> old.created_at then
    raise exception 'Immutable identity fields';
  end if;
  new.updated_at = now();
  return new;
end $$;

revoke all on function public.hl_guard_update() from public;

create trigger hl_report_touch
before update on public.hl_reports
for each row execute function public.hl_guard_update();

alter table public.hl_reports enable row level security;
revoke all on public.hl_reports from anon, authenticated;
grant select, insert, update on public.hl_reports to anon, authenticated;

create policy hl_reports_select on public.hl_reports
  for select to anon, authenticated
  using (public.has_write_key());

create policy hl_reports_insert on public.hl_reports
  for insert to anon, authenticated
  with check (public.has_write_key() and "date" <= (now() at time zone 'Asia/Jakarta')::date);

create policy hl_reports_update on public.hl_reports
  for update to anon, authenticated
  using (public.has_write_key())
  with check (public.has_write_key() and "date" <= (now() at time zone 'Asia/Jakarta')::date);
