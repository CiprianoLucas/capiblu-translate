import { useEffect, useState } from "react";
import { appWindow } from "@tauri-apps/api/window";
import Scanner from "./windows/Scanner";
import Control from "./windows/Control";

function App() {
  const [label, setLabel] = useState<string | null>(null);

  useEffect(() => {
    let isMounted = true;

    const resolveLabel = async () => {
      try {
        const currentLabel = appWindow.label;
        if (isMounted) {
          setLabel(currentLabel);
        }
      } catch {
        if (isMounted) {
          setLabel("control_window");
        }
      }
    };

    void resolveLabel();

    return () => {
      isMounted = false;
    };
  }, []);

  if (label === "scanner_window") {
    return <Scanner />;
  }

  return <Control />;
}

export default App;
