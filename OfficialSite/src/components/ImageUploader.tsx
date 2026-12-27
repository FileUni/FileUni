import { useState, useRef, useEffect } from 'react';
import { X, Upload, FileText, Loader2 } from 'lucide-react';
import { getImageUploaderMessages, interpolateMessages } from '../i18n/user';

interface FileItem {
  id: string;
  file: File;
  preview: string;
  isImage: boolean;
}

interface Props {
  maxFiles?: number;
  onFilesChange: (files: File[]) => void;
  lang?: import('../i18n/core').SupportedLocale;
  accept?: string;
}


export default function ImageUploader({ maxFiles = 5, onFilesChange, lang = 'en', accept = "image/*,.log,.txt" }: Props) {
  const [fileItems, setFileItems] = useState<FileItem[]>([]);
  const [isProcessing, setIsProcessing] = useState(false);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const i18n = getImageUploaderMessages(lang);


  const compressImage = (file: File): Promise<File> => {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.readAsDataURL(file);
      reader.onload = (event) => {
        const img = new Image();
        img.src = event.target?.result as string;
        img.onload = () => {
          const canvas = document.createElement('canvas');
          let width = img.width;
          let height = img.height;


          const MAX_WIDTH = 1920;
          const MAX_HEIGHT = 1080;

          if (width > height) {
            if (width > MAX_WIDTH) {
              height *= MAX_WIDTH / width;
              width = MAX_WIDTH;
            }
          } else {
            if (height > MAX_HEIGHT) {
              width *= MAX_HEIGHT / height;
              height = MAX_HEIGHT;
            }
          }

          canvas.width = width;
          canvas.height = height;
          const ctx = canvas.getContext('2d');
          ctx?.drawImage(img, 0, 0, width, height);


          let quality = 0.8;
          const attemptBlob = () => {
            canvas.toBlob((blob) => {
              if (blob) {
                if (blob.size > 1024 * 1024 && quality > 0.1) {
                  quality -= 0.1;
                  attemptBlob();
                } else {
                  const compressedFile = new File([blob], file.name, {
                    type: 'image/jpeg',
                    lastModified: Date.now(),
                  });
                  resolve(compressedFile);
                }
              } else {
                reject(new Error('Canvas toBlob failed'));
              }
            }, 'image/jpeg', quality);
          };
          attemptBlob();
        };
        img.onerror = () => reject(new Error('Image load failed'));
      };
      reader.onerror = () => reject(new Error('FileReader failed'));
    });
  };


  const handleFiles = async (files: FileList | null) => {
    if (!files) return;

    setIsProcessing(true);
    const newFiles = Array.from(files);
    const availableSlots = maxFiles - fileItems.length;
    const filesToProcess = newFiles.slice(0, availableSlots);

    const newItems: FileItem[] = [];

    for (const file of filesToProcess) {
      try {
        let finalFile = file;
        const isImage = file.type.startsWith('image/');

        if (isImage) {
          finalFile = await compressImage(file);
        }

        if (finalFile.size > 1024 * 1024) {
          alert(`${file.name}: ${i18n.tooLarge}`);
          continue;
        }

        newItems.push({
          id: Math.random().toString(36).substring(7),
          file: finalFile,
          preview: isImage ? URL.createObjectURL(finalFile) : '',
          isImage
        });
      } catch (err) {
        console.error('File processing error:', err);
      }
    }

    const updatedItems = [...fileItems, ...newItems];
    setFileItems(updatedItems);
    onFilesChange(updatedItems.map(item => item.file));
    setIsProcessing(false);
  };


  useEffect(() => {
    return () => {
      fileItems.forEach(item => {
        if (item.preview) URL.revokeObjectURL(item.preview);
      });
    };
  }, []);


  const removeItem = (id: string) => {
    const updatedItems = fileItems.filter(item => {
      if (item.id === id) {
        if (item.preview) URL.revokeObjectURL(item.preview);
        return false;
      }
      return true;
    });
    setFileItems(updatedItems);
    onFilesChange(updatedItems.map(item => item.file));
  };

  return (
    <div className="space-y-4">
      <div
        onClick={() => !isProcessing && fileInputRef.current?.click()}
        className={`group border-2 border-dashed rounded-xl p-4 flex flex-col items-center justify-center transition-all cursor-pointer bg-muted/20
          ${(fileItems.length >= maxFiles || isProcessing) ? 'opacity-50 pointer-events-none' : 'hover:border-primary hover:bg-primary/5'}`}
      >
        <div className="flex items-center gap-3">
          {isProcessing ? (
            <Loader2 className="h-5 w-5 text-primary animate-spin" />
          ) : (
            <Upload className="h-5 w-5 text-muted-foreground group-hover:text-primary transition-colors" />
          )}
          <div className="text-left">
            <p className="text-sm font-bold">{isProcessing ? i18n.compressing : i18n.dragDrop}</p>
            <p className="text-sm text-muted-foreground">{interpolateMessages(i18n.limitTemplate, { max: String(maxFiles) })}</p>
          </div>
        </div>
        <input
          ref={fileInputRef}
          type="file"
          multiple
          accept={accept}
          onChange={(e) => handleFiles(e.target.files)}
          className="hidden"
        />
      </div>

      {fileItems.length > 0 && (
        <div className="grid grid-cols-3 sm:grid-cols-5 gap-3">
          {fileItems.map((item) => (
            <div key={item.id} className="relative group aspect-square rounded-lg overflow-hidden border bg-card shadow-sm">
              {item.isImage ? (
                <img src={item.preview} alt="preview" className="w-full h-full object-cover" />
              ) : (
                <div className="w-full h-full flex flex-col items-center justify-center p-2 text-center">
                   <FileText className="h-6 w-6 text-muted-foreground mb-1" />
                   <span className="text-sm truncate w-full px-1 font-medium">{item.file.name}</span>
                </div>
              )}
              <button
                type="button"
                onClick={(e) => { e.stopPropagation(); removeItem(item.id); }}
                className="absolute top-1 right-1 p-1 bg-black/60 text-white rounded-full opacity-0 group-hover:opacity-100 transition-opacity hover:bg-destructive"
              >
                <X className="h-2.5 w-2.5" />
              </button>
              <div className="absolute bottom-0 left-0 right-0 bg-black/40 text-sm text-white px-1 py-0.5 truncate text-center backdrop-blur-sm">
                {(item.file.size / 1024).toFixed(0)} KB
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
