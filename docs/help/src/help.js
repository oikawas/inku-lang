// The one script of the user help, loaded with defer on every page. No dependencies.
// It marks the section being read in the contents on the left, and on a narrow screen opens the
// contents behind the ☰ button (a press on one of its entries, Escape or a press outside closes it).
// Without it the pages still read: the contents stand above the text on a narrow screen, and the
// pictures open large with CSS alone (help.css, :target).
(() => {
	const body = document.body;
	const wasNoJs = body.classList.contains('no-js');
	body.classList.remove('no-js');

	const nav = document.getElementById('nav');
	const toggle = document.querySelector('.nav-toggle');
	if (!nav) return;

	// Without the script the contents stood above the text; now they have moved aside, so a page
	// opened at a heading is brought back to that heading. An open picture is left as it is.
	if (wasNoJs && location.hash) {
		const target = document.getElementById(decodeURIComponent(location.hash.slice(1)));
		if (target && !target.classList.contains('lightbox')) target.scrollIntoView();
	}

	const links = [...nav.querySelectorAll('.nav-list a[href^="#"]')];
	const sections = links.map((link) => document.getElementById(link.getAttribute('href').slice(1))?.closest('section')).filter(Boolean);

	let ticking = false;
	const mark = () => {
		ticking = false;
		if (!sections.length) return;
		const line = window.innerHeight * 0.25;
		let current = 0;
		sections.forEach((section, k) => {
			if (section.getBoundingClientRect().top <= line) current = k;
		});
		// At the very end of the page the last section is the one being read, however short.
		if (window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 2) current = sections.length - 1;
		links.forEach((link, k) => {
			const on = k === current;
			link.classList.toggle('active', on);
			if (on) link.setAttribute('aria-current', 'location');
			else link.removeAttribute('aria-current');
		});
	};
	const schedule = () => {
		if (!ticking) {
			ticking = true;
			requestAnimationFrame(mark);
		}
	};
	window.addEventListener('scroll', schedule, { passive: true });
	window.addEventListener('resize', schedule);
	mark();

	if (!toggle) return;
	const setOpen = (open) => {
		nav.classList.toggle('open', open);
		toggle.setAttribute('aria-expanded', String(open));
	};
	toggle.addEventListener('click', () => setOpen(!nav.classList.contains('open')));
	nav.addEventListener('click', (event) => {
		if (event.target.closest('a')) setOpen(false);
	});
	document.addEventListener('click', (event) => {
		if (nav.classList.contains('open') && !nav.contains(event.target) && !toggle.contains(event.target)) setOpen(false);
	});
	document.addEventListener('keydown', (event) => {
		if (event.key === 'Escape' && nav.classList.contains('open')) {
			setOpen(false);
			toggle.focus();
		}
	});
})();
