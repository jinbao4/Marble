const ANYTIME = ["Welcome back", "What are we playing?"];

function byTime(hour: number) {
	if (hour < 5) return ["Still up?", "Late night listening"];
	if (hour < 12) return ["Good morning"];
	if (hour < 18) return ["Good afternoon"];
	return ["Good evening"];
}

const KEY = "ssc:greeting";

export function nextGreeting(hour = new Date().getHours(), random = Math.random): string {
	let last: string | null = null;
	try {
		last = localStorage.getItem(KEY);
	} catch {}
	const choices = [...ANYTIME, ...byTime(hour)].filter((text) => text !== last);
	const greeting = choices[Math.floor(random() * choices.length)];
	try {
		localStorage.setItem(KEY, greeting);
	} catch {}
	return greeting;
}
