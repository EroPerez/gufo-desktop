<script lang="ts">
  let {
    message,
    confirm,
    onanswer,
  }: { message: string; confirm: string; onanswer: (yes: boolean) => void } = $props();

  function open(dialog: HTMLDialogElement) {
    dialog.showModal();
  }
</script>

<dialog class="card" {@attach open} oncancel={() => onanswer(false)}>
  <p>{message}</p>
  <div class="actions">
    <button type="button" onclick={() => onanswer(false)}>Cancelar</button>
    <button type="button" class="primary" onclick={() => onanswer(true)}>{confirm}</button>
  </div>
</dialog>
