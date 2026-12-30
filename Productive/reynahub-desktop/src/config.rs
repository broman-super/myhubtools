// Kredensial & endpoint, disalin dari Productive/Project_develop/src/config.js
// dan Productive/Project_develop/src/supabase.js.
pub const SUPABASE_URL: &str = "https://iyraamxkrygtzsqkvnqz.supabase.co";
pub const SUPABASE_ANON_KEY: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6Iml5cmFhbXhrcnlndHpzcWt2bnF6Iiwicm9sZSI6ImFub24iLCJpYXQiOjE3ODY1MDE3NTQsImV4cCI6MjEwMjA3Nzc1NH0.g9naRe6CJaZ-FIZHjUkVx_62GZlxVFixQbIUzDF3M7s";
pub const GAS_URL: &str = "https://script.google.com/macros/s/AKfycbwIz-CDpL3Fnti3bmBisTVTNYoSbQxwXGH1ijZqxX8PunRUaCkNJU7JMRPv-6W9I9bkVQ/exec";
// Token bersama tim (tertanam di klien web publik); bukan rahasia.
pub const WRITE_TOKEN: &str = "f71777528484496aa4dc15b12fdfca88";
// Bridge GAS khusus Pendataan Paket (outbound-track.html SCRIPT_URL); payung tulis service_role.
pub const OUTBOUND_GAS_URL: &str = "https://script.google.com/macros/s/AKfycbwlD6rjMl_oONgJyo4hSPZgvKuJeEU8WtTM_p4AEn1aWtKy101S2_OH7oM8FzMD_8qy/exec";
// Web App GAS Activity Tracker, disalin dari Productive/activity-tracker/assets/config.js.
pub const ACTIVITY_GAS_URL: &str = "https://script.google.com/macros/s/AKfycbwNPC8SwiV_K1kAca9R5CCfTeQr8RlMNQn6elLoRQfC11xIkYHiPE_BaUtFYSO5VzIVvQ/exec";
// Web App GAS TaskSpace/Planner, disalin dari Productive/planner/taskschedule.html (GAS_URL).
pub const PLANNER_GAS_URL: &str = "https://script.google.com/macros/s/AKfycbzpX8xu2sZ1gB0DnYQzDWGSns_psClx5GYKgyBul_dvQI2_uhQs61R6-Q8pBb-8o0u6/exec";
// Project Supabase khusus Analytic Dashboard, disalin dari Productive/analytic/Analytic.html.
// Anon key read-only (RLS anon SELECT; RPC rekap_dashboard).
pub const ANALYTIC_SUPABASE_URL: &str = "https://ciukvojsknsdnkysbpjl.supabase.co";
pub const ANALYTIC_SUPABASE_ANON_KEY: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6ImNpdWt2b2pza25zZG5reXNicGpsIiwicm9sZSI6ImFub24iLCJpYXQiOjE3ODYwODM3NDgsImV4cCI6MjEwMTY1OTc0OH0.VlOnxyhan-pydisulQ6jT9g89eFbgwzPwuMrMRYRu7M";
// Supabase project UNITOOLS + Edge Function nwb-api, disalin dari
// Productive/nwb-analytics/js/cloud-config.js (publishable key publik).
pub const NWB_FUNCTION_URL: &str = "https://iyraamxkrygtzsqkvnqz.supabase.co/functions/v1";
pub const NWB_PUBLISHABLE_KEY: &str = "sb_publishable_gkmNDabulhnMAbVCr_YHcw_nej2dyLC";
