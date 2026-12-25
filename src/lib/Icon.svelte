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
    copy: "M9 9h11v11H9zM5 15H4V4h11v1",
  };
  let { name }: { name: keyof typeof paths } = $props();
</script>

<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={paths[name]} />
</svg>
