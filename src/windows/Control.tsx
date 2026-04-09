import { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/tauri";
import {
  getLanguageLabel,
  getStoredUiLanguage,
  storeUiLanguage,
  SUPPORTED_LANGUAGES,
  t,
  type UiLanguage,
} from "../i18n";

type ChatSide = "left" | "right";
type ChatColor = "blue" | "pink" | "yellow" | "green" | "purple" | string;

type ChatItem =
  | { obs: string }
  | {
      contact: string;
      message: string;
      side: ChatSide;
      datetime: string;
      color: ChatColor;
    };

type LanguageStateSnapshot = {
  mode: string;
  manual_language: string | null;
  detected_chat_language: string | null;
  applied_chat_language: string;
  reply_target_language: string;
};

type ChatExtractedEvent = {
  items: ChatItem[];
  detected_chat_language: string;
  applied_chat_language: string;
  reply_target_language: string;
  language_mode: string;
};

type TranslationResponse = {
  translated_text: string;
  back_translation: string;
  target_language: string;
};

type OpenAiTokenStatus = {
  configured: boolean;
  source: "saved" | "env" | "missing" | string;
};

const bubbleByColor: Record<string, string> = {
  blue: "bg-blue-500/20 border-blue-400/50",
  pink: "bg-pink-500/20 border-pink-400/50",
  yellow: "bg-yellow-500/20 border-yellow-400/50",
  green: "bg-emerald-500/20 border-emerald-400/50",
  purple: "bg-purple-500/20 border-purple-400/50",
};

function EyeIcon() {
  return (
    <svg viewBox="0 0 24 24" className="h-7 w-7" aria-hidden="true">
      <path
        d="M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6S2 12 2 12Zm10 3.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Z"
        fill="currentColor"
      />
    </svg>
  );
}

function EyeOffIcon() {
  return (
    <svg viewBox="0 0 24 24" className="h-7 w-7" aria-hidden="true">
      <path
        d="M3.3 2.2 2.2 3.3l4 4C3.8 9 2 12 2 12s3.5 6 10 6c2.4 0 4.5-.8 6.1-1.9l2.6 2.6 1.1-1.1L3.3 2.2Zm8.7 13.3a3.5 3.5 0 0 1-3.5-3.5c0-.4.1-.8.2-1.1l4.4 4.4c-.3.1-.7.2-1.1.2Zm0-9.5c6.5 0 10 6 10 6s-1.4 2.4-4.2 4.1l-1.5-1.5a5.5 5.5 0 0 0-6.9-6.9L8 6.2c1.2-.4 2.5-.7 4-.7Z"
        fill="currentColor"
      />
    </svg>
  );
}

function GlobeIcon() {
  return (
    <svg viewBox="0 0 24 24" className="h-7 w-7" aria-hidden="true">
      <path
        d="M4 5h7v2H8.9l-.6 1.6h2.3L14 18h-2.1l-.8-2.3H7.9L7.1 18H5l3.3-9H6V7h2.9L9.5 5H4Z"
        fill="currentColor"
      />
      <path
        d="M8.6 13.8h1.8l-.9-2.5-.9 2.5Z"
        fill="currentColor"
      />
      <path
        d="M14.2 7h5.4v1.5h-2.1c-.2 1.4-.9 2.9-1.9 4.1.6.5 1.3 1 2.1 1.4l-.8 1.4c-.9-.5-1.7-1.1-2.4-1.7-.7.7-1.5 1.3-2.4 1.7l-.8-1.4c.8-.4 1.5-.9 2.1-1.4-1-1.2-1.7-2.7-1.9-4.1h-2.1V7h3.7v-1.4h1.5V7Zm-1.2 1.5c.2 1 .6 2 1.3 2.8.6-.8 1.1-1.8 1.3-2.8H13Z"
        fill="currentColor"
      />
    </svg>
  );
}

function Control() {
  const [chatItems, setChatItems] = useState<ChatItem[]>([]);
  const [inputText, setInputText] = useState("");
  const [translatedText, setTranslatedText] = useState("");
  const [backTranslation, setBackTranslation] = useState("");
  const [isTranslating, setIsTranslating] = useState(false);
  const [isTranslatingChat, setIsTranslatingChat] = useState(false);
  const [detectedChatLanguage, setDetectedChatLanguage] = useState<string>("unknown");
  const [appliedChatLanguage, setAppliedChatLanguage] = useState<string>("pt-BR");
  const [replyTargetLanguage, setReplyTargetLanguage] = useState<string>("en");
  const [scannerClickThrough, setScannerClickThrough] = useState(false);
  const [copyMessage, setCopyMessage] = useState("");
  const [uiLanguage, setUiLanguage] = useState<UiLanguage>("pt");
  const [isLanguageMenuOpen, setIsLanguageMenuOpen] = useState(false);
  const [isTokenEditorOpen, setIsTokenEditorOpen] = useState(false);
  const [openAiTokenInput, setOpenAiTokenInput] = useState("");
  const [openAiTokenStatus, setOpenAiTokenStatus] = useState<OpenAiTokenStatus>({
    configured: false,
    source: "missing",
  });
  const [tokenSaveMessage, setTokenSaveMessage] = useState("");
  const [isSavingToken, setIsSavingToken] = useState(false);

  const tr = (key: string) => t(uiLanguage, key);

  const resolveTokenStatusLabel = (status: OpenAiTokenStatus) => {
    if (!status.configured || status.source === "missing") {
      return tr("openAiTokenMissing");
    }
    return "";
  };

  const applyLanguageState = (state: LanguageStateSnapshot) => {
    setDetectedChatLanguage(state.detected_chat_language ?? "unknown");
    setAppliedChatLanguage(state.applied_chat_language);
    setReplyTargetLanguage(state.reply_target_language);
  };

  useEffect(() => {
    let isMounted = true;

    const bind = async () => {
      const storedLanguage = getStoredUiLanguage();
      if (isMounted) {
        setUiLanguage(storedLanguage);
      }

      const initialLanguageState = await invoke<LanguageStateSnapshot>("set_language_mode", {
        mode: "manual",
        manualLanguage: storedLanguage,
      });
      if (isMounted) {
        applyLanguageState(initialLanguageState);
      }

      const tokenStatus = await invoke<OpenAiTokenStatus>("get_openai_token_status");
      if (isMounted) {
        setOpenAiTokenStatus(tokenStatus);
      }

      const unlisten = await listen<ChatExtractedEvent>("chat_extracted", (event) => {
        if (!isMounted) return;
        setChatItems(event.payload.items);
        setDetectedChatLanguage(event.payload.detected_chat_language || "unknown");
        setAppliedChatLanguage(event.payload.applied_chat_language);
        setReplyTargetLanguage(event.payload.reply_target_language);
      });

      return unlisten;
    };

    let unlistenRef: (() => void) | undefined;
    void bind().then((fn) => {
      unlistenRef = fn;
    });

    return () => {
      isMounted = false;
      if (unlistenRef) {
        unlistenRef();
      }
    };
  }, []);

  const canTranslate = useMemo(
    () => inputText.trim().length > 0 && !isTranslating,
    [inputText, isTranslating],
  );

  const handleTranslate = async () => {
    if (!canTranslate) return;

    setIsTranslating(true);
    try {
      const result = await invoke<TranslationResponse>("translate_user_input", {
        text: inputText,
      });

      setTranslatedText(result.translated_text);
      setBackTranslation(result.back_translation);
      setReplyTargetLanguage(result.target_language);
    } catch (error) {
      setTranslatedText(`${tr("errorTranslateResponsePrefix")} ${String(error)}`);
      setBackTranslation("");
    } finally {
      setIsTranslating(false);
    }
  };

  const handleCopyTranslation = async () => {
    if (!translatedText.trim()) return;
    try {
      await navigator.clipboard.writeText(translatedText);
      setCopyMessage(tr("copySuccess"));
    } catch {
      setCopyMessage(tr("copyFail"));
    }
  };

  const handleTranslateChat = async () => {
    if (isTranslatingChat) return;

    setIsTranslatingChat(true);
    try {
      await invoke("translate_chat_now");
    } catch (error) {
      setTranslatedText(`${tr("errorTranslateChatPrefix")} ${String(error)}`);
    } finally {
      setIsTranslatingChat(false);
    }
  };

  const handleToggleScannerInteraction = async () => {
    const nextClickThrough = !scannerClickThrough;
    try {
      await invoke("set_scanner_clickthrough", { enabled: nextClickThrough });
      setScannerClickThrough(nextClickThrough);
    } catch (error) {
      setTranslatedText(`${tr("errorToggleCapturePrefix")} ${String(error)}`);
    }
  };

  const handleLanguageSelect = async (language: UiLanguage) => {
    setUiLanguage(language);
    storeUiLanguage(language);
    setIsLanguageMenuOpen(false);
    setCopyMessage("");
    try {
      const updated = await invoke<LanguageStateSnapshot>("set_language_mode", {
        mode: "manual",
        manualLanguage: language,
      });
      applyLanguageState(updated);
    } catch (error) {
      setTranslatedText(`${tr("errorTranslateResponsePrefix")} ${String(error)}`);
    }
  };

  const handleSaveOpenAiToken = async () => {
    if (isSavingToken) return;
    setIsSavingToken(true);
    setTokenSaveMessage("");
    try {
      const updated = await invoke<OpenAiTokenStatus>("set_openai_token", {
        token: openAiTokenInput,
      });
      setOpenAiTokenStatus(updated);
      setOpenAiTokenInput("");
      setTokenSaveMessage(tr("tokenSaveSuccess"));
      setIsTokenEditorOpen(false);
    } catch (error) {
      setTokenSaveMessage(`${tr("tokenSaveErrorPrefix")} ${String(error)}`);
    } finally {
      setIsSavingToken(false);
    }
  };

  return (
    <main className="min-h-screen bg-slate-950 text-slate-100 p-4 md:p-6">
      <div className="mx-auto max-w-7xl grid grid-cols-1 gap-4 md:grid-cols-3">
        <section className="rounded-xl border border-slate-700 bg-slate-900 p-4 md:col-span-2">
          <div className="mb-3 flex items-center justify-between gap-3">
            <h2 className="text-sm font-semibold uppercase tracking-wide text-slate-300">
              {tr("chatTranslated")}
            </h2>
            <button
              type="button"
              onClick={handleTranslateChat}
              disabled={isTranslatingChat}
              className="rounded-lg bg-cyan-500 px-4 py-2 text-sm font-medium text-slate-950 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
            >
              {isTranslatingChat ? tr("capturingAndTranslating") : tr("translateChat")}
            </button>
          </div>

          <div className="space-y-3 max-h-[360px] overflow-auto pr-2">
            {chatItems.length === 0 && (
              <p className="text-slate-400 text-sm">
                {tr("awaitingCapturedMessages")}
              </p>
            )}

            {chatItems.map((item, index) => {
              if ("obs" in item) {
                return (
                  <p
                    key={`obs-${index}`}
                    className="mx-auto max-w-[85%] rounded-full border border-slate-700 bg-slate-800 px-3 py-1 text-center text-xs text-slate-300"
                  >
                    {item.obs}
                  </p>
                );
              }

              const colorClass = bubbleByColor[item.color] ?? "bg-slate-700/30 border-slate-500/40";
              return (
                <article
                  key={`${item.contact}-${index}`}
                  className={`max-w-[85%] rounded-xl border px-3 py-2 ${colorClass} ${
                    item.side === "right" ? "ml-auto text-right" : "mr-auto"
                  }`}
                >
                  <div className="flex items-center justify-between gap-3">
                    <p className="text-xs text-slate-300">{item.contact}</p>
                    {item.datetime && (
                      <p className="text-[10px] text-slate-400">{item.datetime}</p>
                    )}
                  </div>
                  <p className="text-sm whitespace-pre-wrap">{item.message}</p>
                </article>
              );
            })}
          </div>

          <div className="mt-4 border-t border-slate-700 pt-4">
            <h3 className="text-sm font-semibold uppercase tracking-wide text-slate-300 mb-2">
              {tr("responseTitle")}
            </h3>
            <textarea
              value={inputText}
              onChange={(event) => setInputText(event.target.value)}
              placeholder={tr("responseInputPlaceholder")}
              className="h-24 w-full resize-none rounded-lg border border-slate-700 bg-slate-950 p-3 text-sm outline-none focus:border-cyan-500"
            />
            <button
              type="button"
              onClick={handleTranslate}
              disabled={!canTranslate}
              className="mt-3 rounded-lg bg-cyan-500 px-4 py-2 text-sm font-medium text-slate-950 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
            >
              {isTranslating ? tr("translating") : tr("translateResponse")}
            </button>

            <div className="mt-4 rounded-lg border border-slate-700 bg-slate-950 p-3">
              <div className="mb-2 flex items-center justify-between gap-3">
                <p className="text-xs text-slate-400">{tr("translatedResponseTitle")}</p>
                <button
                  type="button"
                  onClick={() => void handleCopyTranslation()}
                  disabled={!translatedText.trim()}
                  className="rounded border border-slate-600 px-2 py-1 text-xs text-slate-200 disabled:opacity-50"
                >
                  {tr("copy")}
                </button>
              </div>
              <p className="text-sm text-slate-100 whitespace-pre-wrap min-h-10">
                {translatedText || tr("noTranslationYet")}
              </p>
              {copyMessage && <p className="mt-2 text-xs text-cyan-300">{copyMessage}</p>}

              <details className="mt-3">
                <summary className="cursor-pointer text-xs text-slate-400 hover:text-slate-300">
                  {tr("viewLiteral")}
                </summary>
                <p className="mt-2 text-xs text-slate-400 whitespace-pre-wrap">
                  {backTranslation || tr("noLiteralYet")}
                </p>
              </details>
            </div>
          </div>
        </section>

        <section className="rounded-xl border border-slate-700 bg-slate-900 p-4">
          <div className="mb-3 flex items-center justify-between gap-2">
            <h2 className="text-sm font-semibold uppercase tracking-wide text-slate-300">
              {tr("captureWindowTitle")}
            </h2>
            <div className="flex items-center gap-2">
              <div className="relative">
                <button
                  type="button"
                  onClick={() => setIsLanguageMenuOpen((value) => !value)}
                  className="rounded-xl bg-slate-800 p-4 text-slate-100 hover:bg-slate-700"
                  title={tr("languageSelectorTitle")}
                >
                  <GlobeIcon />
                </button>
                {isLanguageMenuOpen && (
                  <div className="absolute right-0 z-10 mt-2 w-48 rounded-lg border border-slate-700 bg-slate-900 p-1 shadow-xl">
                    {SUPPORTED_LANGUAGES.map((languageCode) => (
                      <button
                        key={languageCode}
                        type="button"
                        onClick={() => void handleLanguageSelect(languageCode)}
                        className={`flex w-full items-center justify-between rounded px-2 py-1 text-left text-sm ${
                          uiLanguage === languageCode
                            ? "bg-cyan-500 text-slate-950"
                            : "text-slate-200 hover:bg-slate-800"
                        }`}
                      >
                        <span>{getLanguageLabel(uiLanguage, languageCode)}</span>
                      </button>
                    ))}
                  </div>
                )}
              </div>
              <button
                type="button"
                onClick={handleToggleScannerInteraction}
                className="rounded-xl bg-slate-800 p-4 text-slate-100 hover:bg-slate-700"
                title={
                  scannerClickThrough
                    ? tr("showCaptureTooltip")
                    : tr("hideCaptureTooltip")
                }
              >
                {scannerClickThrough ? <EyeOffIcon /> : <EyeIcon />}
              </button>
            </div>
          </div>

          <h2 className="text-sm font-semibold uppercase tracking-wide text-slate-300 mb-3">
            {tr("languageTitle")}
          </h2>
          <div className="space-y-3">
            <p className="text-xs text-slate-400">
              {tr("languageCurrentLabel")}:{" "}
              <span className="text-cyan-300">{getLanguageLabel(uiLanguage, uiLanguage)}</span>
            </p>
            <div className="rounded-lg border border-slate-700 bg-slate-950 p-3 text-sm space-y-1">
              <p>
                {tr("detectedLabel")}:{" "}
                <span className="text-cyan-300">{detectedChatLanguage}</span>
              </p>
              <p>
                {tr("chatLabel")}: <span className="text-cyan-300">{appliedChatLanguage}</span>
              </p>
              <p>
                {tr("replyTargetLabel")}:{" "}
                <span className="text-cyan-300">{replyTargetLanguage}</span>
              </p>
            </div>

            <div className="rounded-lg border border-slate-700 bg-slate-950 p-3">
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-slate-400">
                  {tr("openAiTokenStatusLabel")}
                  {resolveTokenStatusLabel(openAiTokenStatus) ? ": " : ""}
                  {resolveTokenStatusLabel(openAiTokenStatus) && (
                    <span className="text-cyan-300">{resolveTokenStatusLabel(openAiTokenStatus)}</span>
                  )}
                </p>
                <button
                  type="button"
                  onClick={() => {
                    setIsTokenEditorOpen((value) => !value);
                    setTokenSaveMessage("");
                  }}
                  className="rounded-md border border-slate-600 px-2 py-1 text-xs text-slate-200 hover:bg-slate-800"
                >
                  {tr("openAiTokenButton")}
                </button>
              </div>

              {isTokenEditorOpen && (
                <div className="mt-3 space-y-2">
                  <input
                    type="password"
                    value={openAiTokenInput}
                    onChange={(event) => setOpenAiTokenInput(event.target.value)}
                    placeholder={tr("openAiTokenInputPlaceholder")}
                    className="w-full rounded-md border border-slate-700 bg-slate-900 px-3 py-2 text-sm outline-none focus:border-cyan-500"
                  />
                  <button
                    type="button"
                    onClick={() => void handleSaveOpenAiToken()}
                    disabled={isSavingToken}
                    className="rounded-md bg-cyan-500 px-3 py-2 text-xs font-medium text-slate-950 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
                  >
                    {isSavingToken ? tr("savingToken") : tr("saveToken")}
                  </button>
                </div>
              )}
              {tokenSaveMessage && (
                <p className="mt-2 text-xs text-cyan-300 whitespace-pre-wrap">{tokenSaveMessage}</p>
              )}
            </div>
          </div>
        </section>
      </div>
    </main>
  );
}

export default Control;
