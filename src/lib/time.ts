// The one place that converts a UTC time to the device's time zone.

/** The time of day of a UTC time in RFC 3339 text, as the device shows it. For example "14:05". */
export function localTime(utc: string, locale?: string, timeZone?: string): string {
  const at = new Date(utc);
  if (Number.isNaN(at.getTime())) return "";
  return at.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit", timeZone });
}

/** A UTC time as the device shows it: the time of day for today, else the date before it. */
export function localMoment(utc: string, now = new Date(), locale?: string, timeZone?: string) {
  const at = new Date(utc);
  if (Number.isNaN(at.getTime())) return "";
  const day = (date: Date) => date.toLocaleDateString(locale, { timeZone });
  const time = localTime(utc, locale, timeZone);
  if (day(at) === day(now)) return time;
  return `${at.toLocaleDateString(locale, { day: "numeric", month: "short", timeZone })}, ${time}`;
}
