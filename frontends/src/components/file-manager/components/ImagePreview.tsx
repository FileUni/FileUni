import React, { useState, useEffect, useRef, useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import { getFileContentUrl } from '@/lib/fileTokens.ts';
import {
  ChevronLeft, ChevronRight,
  ZoomIn, ZoomOut, RotateCw, Maximize2, RotateCcw,
  FlipHorizontal, Layers, List, Image as ImageIcon
} from 'lucide-react';
import { Button } from '@/components/ui/Button.tsx';
import { cn } from '@/lib/utils.ts';
import { useEscapeToCloseTopLayer } from '@/hooks/useEscapeToCloseTopLayer';
import type { FileInfo } from '../types/index.ts';
import { FilePreviewHeader } from './FilePreviewHeader.tsx';

interface Props {
  playlist: FileInfo[];
  initialIndex: number;
  isDark?: boolean;
  headerExtra?: React.ReactNode;
  onClose?: () => void;
}

export const ImagePreview = ({ playlist, initialIndex, isDark, headerExtra, onClose }: Props) => {
  const { t } = useTranslation();
  const [currentIndex, setCurrentIndex] = useState(initialIndex);
  const [imgSrc, setImgSrc] = useState<string>('');
  const imgRef = useRef<HTMLImageElement>(null);
  const [showList, setShowList] = useState(true);
  const [transform, setTransform] = useState({ scale: 1, rotate: 0, flipH: false });
  const activeFile = playlist[currentIndex];

  useEscapeToCloseTopLayer({
    active: true,
    onEscape: () => {
      if (onClose) {
        onClose();
        return;
      }
      const hash = window.location.hash.substring(1);
      const params = new URLSearchParams(hash);
      params.delete('preview_path');
      window.location.hash = params.toString();
    },
  });

  const handleNavigate = useCallback((idx: number) => {
    if (idx >= 0 && idx < playlist.length && idx !== currentIndex) {
      const nextFile = playlist[idx];
      if (!nextFile) return;
      setCurrentIndex(idx);
      const hash = window.location.hash.substring(1);
      const params = new URLSearchParams(hash);
      params.set('preview_path', nextFile.path);
      window.location.hash = params.toString();
    }
  }, [currentIndex, playlist]);

  useEffect(() => {
    if (!activeFile) {
      setImgSrc('');
      return;
    }

    setImgSrc('');

    const fetchToken = async () => {
      try {
        const url = await getFileContentUrl(activeFile.path, { inline: true });
        setImgSrc(url);
      } catch {

      }
    };

    fetchToken();
    document.title = `${activeFile.name} - FileUni`;
    setTransform({ scale: 1, rotate: 0, flipH: false });
  }, [activeFile]);

  useEffect(() => {
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === 'ArrowLeft') handleNavigate(currentIndex - 1);
      if (e.key === 'ArrowRight') handleNavigate(currentIndex + 1);
    };
    window.addEventListener('keydown', handleKey);
    return () => window.removeEventListener('keydown', handleKey);
  }, [currentIndex, handleNavigate]);

  if (!activeFile) {
    return null;
  }

  return (
    <div className={cn("h-screen flex flex-col", isDark ? "dark bg-[#050505] text-white" : "bg-white text-zinc-900")}>
      <FilePreviewHeader
        path={activeFile?.path || ''}
        fileName={activeFile?.name}
        subtitle={`Gallery ${currentIndex + 1}/${playlist.length}`}
        icon={<ImageIcon size={20} />}
        isDark={isDark}
        extra={
          <div className="flex items-center gap-2">
            {headerExtra}
            {playlist.length > 1 && (
              <div className="flex items-center mr-2 border-r border-border pr-2 gap-1">
                <Button variant="ghost" className="h-9 w-9 sm:h-10 sm:w-10 rounded-xl bg-accent/30 hover:bg-accent" onClick={() => handleNavigate(currentIndex - 1)} disabled={currentIndex <= 0}>
                    <ChevronLeft size={16} />
                </Button>
                <Button variant="ghost" className="h-9 w-9 sm:h-10 sm:w-10 rounded-xl bg-accent/30 hover:bg-accent" onClick={() => handleNavigate(currentIndex + 1)} disabled={currentIndex >= playlist.length - 1}>
                    <ChevronRight size={16} />
                </Button>
              </div>
            )}
          </div>
        }
      />

      <div className="flex-1 flex overflow-hidden relative">
        {}
        {playlist.length > 1 && showList && (
          <div className="absolute inset-y-0 left-0 w-56 max-w-[75vw] sm:static sm:w-64 border-r border-border bg-accent/5 flex flex-col shrink-0 z-40 animate-in slide-in-from-left duration-300">
            <div className="p-4 border-b border-border flex items-center justify-between">
              <span className="text-sm font-black tracking-widest text-muted-foreground/40">{t('filemanager.previewModal.playlist')}</span>
              <Layers size={18} className="text-primary opacity-40" />
            </div>
            <div className="flex-1 overflow-y-auto p-2 space-y-1 custom-scrollbar">
              {playlist.map((f, i) => (
                <button
                    type="button"
                    key={f.path}
                    onClick={() => handleNavigate(i)}
                    className={cn(
                        "w-full flex items-center gap-3 p-3 rounded-xl transition-all text-left border",
                        i === currentIndex ? "bg-primary/10 border-primary/20 shadow-inner" : "border-transparent hover:bg-accent"
                    )}
                >
                  <div className={cn("w-10 h-10 rounded-lg flex items-center justify-center shrink-0 text-[14px] font-black bg-accent", i === currentIndex ? "bg-primary text-primary-foreground" : "text-muted-foreground/40")}>
                      {f.name.split('.').pop()}
                  </div>
                  <p className={cn("text-sm font-bold truncate flex-1", i === currentIndex ? "text-primary" : "text-muted-foreground")}>
                      {f.name}
                  </p>
                </button>
              ))}
            </div>
          </div>
        )}

        {}
        <div className="flex-1 relative flex flex-col group min-w-0 bg-checkerboard">
          {}
          <div className="absolute bottom-3 left-1/2 -translate-x-1/2 z-20 flex items-center gap-1 bg-background/80 backdrop-blur-2xl px-2 py-1.5 rounded-2xl border border-border shadow-2xl opacity-100 sm:bottom-auto sm:top-6 sm:gap-1.5 sm:px-4 sm:py-2 sm:opacity-0 sm:group-hover:opacity-100 transition-opacity">
            <Button variant="ghost" size="sm" className="h-8 w-8 sm:h-9 sm:w-9 p-0 rounded-xl" onClick={() => setShowList(!showList)}><List size={18} className={showList ? "text-primary" : ""} /></Button>
            <div className="w-px h-4 bg-border mx-1" />
            <Button variant="ghost" size="sm" className="h-8 w-8 sm:h-9 sm:w-9 p-0 rounded-xl" onClick={() => setTransform(t => ({ ...t, scale: t.scale + 0.2 }))}><ZoomIn size={18} /></Button>
            <Button variant="ghost" size="sm" className="h-8 w-8 sm:h-9 sm:w-9 p-0 rounded-xl" onClick={() => setTransform(t => ({ ...t, scale: Math.max(0.1, t.scale - 0.2) }))}><ZoomOut size={18} /></Button>
            <div className="w-px h-4 bg-border mx-1" />
            <Button variant="ghost" size="sm" className="h-8 w-8 sm:h-9 sm:w-9 p-0 rounded-xl" onClick={() => setTransform(t => ({ ...t, rotate: t.rotate + 90 }))}><RotateCw size={18} /></Button>
            <Button variant="ghost" size="sm" className="h-8 w-8 sm:h-9 sm:w-9 p-0 rounded-xl" onClick={() => setTransform(t => ({ ...t, flipH: !t.flipH }))}><FlipHorizontal size={18} /></Button>
            <Button variant="ghost" size="sm" className="h-8 w-8 sm:h-9 sm:w-9 p-0 rounded-xl" onClick={() => setTransform({ scale: 1, rotate: 0, flipH: false })}><RotateCcw size={18} /></Button>
            <div className="w-px h-4 bg-border mx-1" />
            <Button variant="ghost" size="sm" className="h-9 w-9 p-0 rounded-xl text-primary" onClick={() => imgRef.current?.requestFullscreen()}><Maximize2 size={18} /></Button>
          </div>

          {}
          <div className="flex-1 flex items-center justify-center overflow-hidden relative p-1 sm:p-4 select-none">
            {}
            {playlist.length > 1 && currentIndex > 0 && (
              <button
                type="button"
                className="absolute left-0 top-0 bottom-0 w-1/3 flex items-center justify-start pl-4 opacity-0 hover:opacity-100 transition-opacity z-10"
                onClick={() => handleNavigate(currentIndex - 1)}
              >
                <div className="bg-black/40 backdrop-blur-md p-3 rounded-full hover:bg-black/60 transition-colors">
                  <ChevronLeft size={32} className="text-white" />
                </div>
              </button>
            )}

            {}
            {playlist.length > 1 && currentIndex < playlist.length - 1 && (
              <button
                type="button"
                className="absolute right-0 top-0 bottom-0 w-1/3 flex items-center justify-end pr-4 opacity-0 hover:opacity-100 transition-opacity z-10"
                onClick={() => handleNavigate(currentIndex + 1)}
              >
                <div className="bg-black/40 backdrop-blur-md p-3 rounded-full hover:bg-black/60 transition-colors">
                  <ChevronRight size={32} className="text-white" />
                </div>
              </button>
            )}

            {}
            {imgSrc && (
              <img
                ref={imgRef}
                src={imgSrc}
                alt={activeFile.name}
                className="max-w-full max-h-full sm:max-w-[95%] sm:max-h-[95%] shadow-2xl object-contain"
                style={{
                  transform: `scale(${transform.scale}) rotate(${transform.rotate}deg) scaleX(${transform.flipH ? -1 : 1})`,
                }}
              />
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
