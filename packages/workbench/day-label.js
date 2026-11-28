// The day label of the project list and of the settings rows: a relative day for the last week and the date for older days.
/** The relative day of the last opening: today, yesterday, N days ago within the last week, and M/D for older days. */
export function dayLabel(time, nowTime) {
  const day = (value) => { const d = new Date(value); return Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 86400000; };
  const days = Math.round(day(nowTime) - day(time));
  if (days <= 0) return '오늘';
  if (days === 1) return '어제';
  if (days < 7) return `${days}일 전`;
  const d = new Date(time);
  return `${d.getMonth() + 1}월 ${d.getDate()}일`;
}
