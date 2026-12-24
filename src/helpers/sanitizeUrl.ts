const TRACKING_PARAMS = new Set([
  "fbclid", "gclid", "gclsrc", "dclid", "gbraid", "wbraid", "msclkid", "yclid",
  "twclid", "ttclid", "li_fat_id", "igshid", "igsh", "mc_cid", "mc_eid",
  "_hsenc", "_hsmi", "__hssc", "__hstc", "__hsfp", "hsctatracking",
  "mkt_tok", "oly_enc_id", "oly_anon_id", "vero_id", "vero_conv",
  "_openstat", "rb_clickid", "s_cid", "ref_src", "ref_url", "spm",
  "si", "feature", "pp", "cmpid", "ocid", "ncid", "sr_share", "share_id",
  "trk", "trkid", "trkcampaign", "fb_action_ids", "fb_action_types",
  "fb_source", "fb_ref", "ga_source", "ga_medium", "ga_term", "ga_content",
  "ga_campaign", "ga_place", "at_medium", "at_campaign", "wt_mc", "piwik_campaign",
  "piwik_kwd", "pk_campaign", "pk_kwd", "pk_source", "pk_medium", "matomo_campaign",
]);

const TRACKING_PREFIXES = ["utm_", "mtm_", "hsa_", "stm_"];

/** Resolves a possibly relative URL against `base`. Returns the input unchanged if it can't be resolved. */
export function resolveUrl(url: string | undefined, base: string | undefined): string | undefined {
  if (!url) return url;
  if (!base) return url;
  try {
    return new URL(url, base).toString();
  } catch {
    return url;
  }
}

/** Returns the URL if it is a web page outside of the app, whose own address is http(s) on some platforms. */
export function externalPageUrl(url: string | undefined): string | undefined {
  try {
    // A protocol-relative URL stays as it is when there is no base to resolve it
    const { protocol, origin, href } = new URL((url ?? "").replace(/^\/\//, "https://"));
    const isWebPage = protocol === "http:" || protocol === "https:";
    return isWebPage && origin !== window.location.origin ? href : undefined;
  } catch {
    return undefined;
  }
}

/** Resolves every URL in a srcset attribute against `base`. */
export function resolveSrcSet(srcset: string | undefined, base: string | undefined): string | undefined {
  if (!srcset) return srcset;
  return srcset
    .split(",")
    .map((candidate) => {
      const [url, ...descriptor] = candidate.trim().split(/\s+/);
      return [resolveUrl(url, base), ...descriptor].join(" ");
    })
    .join(", ");
}

/** Removes well-known tracking query parameters. Returns the input unchanged if it isn't a valid URL. */
export function sanitizeUrl(url: string): string {
  try {
    const parsed = new URL(url);
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return url;

    for (const key of Array.from(parsed.searchParams.keys())) {
      const lower = key.toLowerCase();
      if (TRACKING_PARAMS.has(lower) || TRACKING_PREFIXES.some((p) => lower.startsWith(p))) {
        parsed.searchParams.delete(key);
      }
    }
    return parsed.toString();
  } catch {
    return url;
  }
}
