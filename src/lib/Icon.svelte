<script lang="ts">
  const paths = {
    compose: "M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4Z",
    chat: "M21 12a8 8 0 0 1-8 8H4l2-3a8 8 0 1 1 15-5Z",
    server: "M4 4h16v6H4zM4 14h16v6H4zM8 7h.01M8 17h.01",
    box: "M12 3 4 7v10l8 4 8-4V7zM4 7l8 4 8-4M12 11v10",
    puzzle: "M10 4a2 2 0 0 1 4 0v2h4v4h-2a2 2 0 0 0 0 4h2v5h-5v-2a2 2 0 0 0-4 0v2H5v-5h2a2 2 0 0 0 0-4H5V6h5z",
    sliders: "M4 7h10M18 7h2M4 17h4M12 17h8M16 5v4M10 15v4",
    close: "M6 6l12 12M18 6 6 18",
    plug: "M9 3v5M15 3v5M6 8h12v4a6 6 0 0 1-12 0zM12 18v3",
    send: "M12 19V5M6 11l6-6 6 6",
    stop: "M7 7h10v10H7z",
    play: "M8 5v14l11-7z",
    audio: "M4 10v4M8 6v12M12 3v18M16 7v10M20 10v4",
    image: "M4 5h16v14H4zM4 16l5-5 5 5 3-3 3 3M15 9h.01",
    video: "M3 6h12v12H3zM15 10l6-3v10l-6-3",
    tools: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    search: "M11 4a7 7 0 1 1 0 14 7 7 0 0 1 0-14zM20 20l-4-4",
    sidebar: "M5 4h14a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM9 4v16",
    gear: "M12 9a3 3 0 1 1 0 6 3 3 0 0 1 0-6zM19 12l2 1-2 4-2-1-2 1v3h-6v-3l-2-1-2 1-2-4 2-1v-2L3 9l2-4 2 1 2-1V2h6v3l2 1 2-1 2 4-2 1z",
    download: "M12 4v11M7 11l5 5 5-5M5 20h14",
    brain: "M12 5a3 3 0 0 0-6 1 3 3 0 0 0-1 5 3 3 0 0 0 2 5 3 3 0 0 0 5 2zM12 5a3 3 0 0 1 6 1 3 3 0 0 1 1 5 3 3 0 0 1-2 5 3 3 0 0 1-5 2z",
    activity: "M5 4h14a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM7 13l3-3 3 4 4-5",
    globe: "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18",
    cpu: "M7 7h10v10H7zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4",
    file: "M7 3h7l5 5v13H7zM14 3v5h5",
    sun: "M12 8a4 4 0 1 1 0 8 4 4 0 0 1 0-8zM12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5 19 19M19 5l-1.5 1.5M6.500 17.5 5 19",
    copy: "M9 9h11v11H9zM5 15H4V4h11v1",
  };
  let { name }: { name: keyof typeof paths } = $props();
</script>

<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={paths[name]} />
</svg>
