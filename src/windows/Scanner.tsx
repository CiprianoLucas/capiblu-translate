function Scanner() {
  return (
    <main className="relative h-screen w-screen bg-transparent">
      <div className="h-full w-full border-2 border-cyan-400/70 box-border">
        <div
          className="h-8 w-full bg-cyan-500/20 cursor-move"
          data-tauri-drag-region
          title="Arraste para mover a janela"
        />

        <div className="h-[calc(100%-2rem)] w-full bg-transparent pointer-events-none" />
      </div>
    </main>
  );
}

export default Scanner;
