// The one place that converts a UTC time to the device's time zone.

/** The time of day of a UTC time in RFC 3339 text, as the device shows it. For example "14:05". */
export function localTime(utc: string, locale?: string, timeZone?: string): string {
  const at = new Date(utc);
  if (Number.isNaN(at.getTime())) return "";
  return at.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit", timeZone });
}
