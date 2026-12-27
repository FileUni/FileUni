import { useState, useEffect, type ChangeEvent } from 'react';
import { PasswordInput, PasswordStrengthMeter } from '@fileuni/ts-shared/password-fields';
import { useI18n } from './AppShell';
import { getSettingsFormMessages, interpolateMessages } from '../i18n/user';
import { Mail, Lock, ShieldCheck } from 'lucide-react';
import { readJson, type ApiMessagePayload } from '../lib/http';

type ProfileResponse = {
  email?: string | null;
  email_verified?: number;
  security_question?: string | null;
};


export default function SettingsForm() {
  const { lang } = useI18n();
  const i18n = getSettingsFormMessages(lang);

  const [activeTab, setActiveTab] = useState('profile');
  const [userData, setUserData] = useState<ProfileResponse | null>(null);
  const [email, setEmail] = useState('');
  const [securityData, setSecurityData] = useState({ question: '', answer: '' });
  const [passwordData, setPasswordData] = useState({ current: '', new: '', confirm: '' });
  const [isChangingEmail, setIsChangingEmail] = useState(false);
  const [countdown, setCountdown] = useState(0);
  const [loading, setLoading] = useState(false);
  const [sendingLink, setSendingLink] = useState(false);
  const [message, setMessage] = useState({ type: '', text: '' });

  useEffect(() => {
    let timer: any;
    if (countdown > 0) {
      timer = setInterval(() => {
        setCountdown(prev => prev - 1);
      }, 1000);
    }
    return () => clearInterval(timer);
  }, [countdown]);


  const getPasswordStrength = (pw: string) => {
    if (!pw) return 0;
    let strength = 0;
    if (pw.length >= 8) strength++;
    if (/[A-Z]/.test(pw)) strength++;
    if (/[0-9]/.test(pw)) strength++;
    if (/[^A-Za-z0-9]/.test(pw)) strength++;
    return strength;
  };

  const strength = getPasswordStrength(passwordData.new);
  const strengthLabels = [i18n.weak, i18n.weak, i18n.medium, i18n.strong, i18n.veryStrong];
  const strengthColors = ['text-red-500', 'text-red-500', 'text-orange-500', 'text-blue-500', 'text-green-500'];
  const strengthBgs = ['bg-red-500', 'bg-red-500', 'bg-orange-500', 'bg-blue-500', 'bg-green-500'];
  const strengthLabel = strengthLabels[strength];
  const strengthColor = strengthColors[strength];
  const strengthBg = strengthBgs[strength];

  useEffect(() => {
    fetch('/api/auth/update-profile')
      .then((response) => readJson<ProfileResponse>(response))
      .then((data) => {
        setUserData(data);
        setEmail(data.email || '');
        setSecurityData({ question: data.security_question || '', answer: '' });
      });
  }, []);


  const handleUpdateProfile = async (e: React.SyntheticEvent<HTMLFormElement>) => {
    e.preventDefault();
    setLoading(true);
    setMessage({ type: '', text: '' });
    try {
      const res = await fetch('/api/auth/update-profile', {
        method: 'POST',
        body: JSON.stringify({
          security_question: securityData.question,
          security_answer: securityData.answer || undefined
        }),
        headers: { 'Content-Type': 'application/json' }
      });
      if (res.ok) {
        setMessage({ type: 'success', text: i18n.success });
      } else {
        const d = await readJson<ApiMessagePayload>(res);
        setMessage({ type: 'error', text: d.error || i18n.error });
      }
    } catch (e) {
      setMessage({ type: 'error', text: i18n.error });
    } finally { setLoading(false); }
  };


  const handleUpdatePassword = async (e: React.SyntheticEvent<HTMLFormElement>) => {
    e.preventDefault();
    if (passwordData.new !== passwordData.confirm) {
       setMessage({ type: 'error', text: i18n.passwordMismatch });
       return;
    }
    if (passwordData.new.length < 8) {
      setMessage({ type: 'error', text: i18n.passwordLength });
      return;
    }
    setLoading(true);
    setMessage({ type: '', text: '' });
    try {
      const res = await fetch('/api/auth/update-profile', {
        method: 'POST',
        body: JSON.stringify({
          password: passwordData.new,
          currentPassword: passwordData.current
        }),
        headers: { 'Content-Type': 'application/json' }
      });
      if (res.ok) {
        setMessage({ type: 'success', text: i18n.success });
        setPasswordData({ current: '', new: '', confirm: '' });
      } else {
        const d = await readJson<ApiMessagePayload>(res);
        setMessage({ type: 'error', text: d.error || i18n.error });
      }
    } catch (e) {
      setMessage({ type: 'error', text: i18n.error });
    } finally { setLoading(false); }
  };


  const handleSendBindLink = async () => {
    if (!email || countdown > 0) return;

    if (!email.includes('@')) {
      setMessage({ type: 'error', text: i18n.invalidEmail });
      return;
    }

    setSendingLink(true);
    setMessage({ type: '', text: '' });

    try {
      const res = await fetch('/api/auth/send-verification', {
        method: 'POST',
        body: JSON.stringify({ email, type: 'bind' }),
        headers: { 'Content-Type': 'application/json' }
      });

      if (res.ok) {
        setMessage({ type: 'success', text: i18n.linkSent });
        setCountdown(60);
        setUserData((current) => current ? {
          ...current,
          email,
          email_verified: 0,
        } : current);
        setIsChangingEmail(false);
      } else {
        const d = await readJson<ApiMessagePayload>(res);
        if (typeof d.retryAfter === 'number' && d.retryAfter > 0) {
          setCountdown(d.retryAfter);
        }
        setMessage({ type: 'error', text: d.error || i18n.error });
      }
    } catch (e) {
      setMessage({ type: 'error', text: i18n.error });
    } finally {
      setSendingLink(false);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <h1 className="text-2xl font-black tracking-tight">{i18n.title}</h1>
      </div>

      {message.text && (
        <div className={`p-3 rounded-lg text-sm border ${message.type === 'success' ? 'bg-green-500/10 text-green-600 border-green-500/20' : 'bg-red-500/10 text-red-600 border-red-500/20'}`}>
          {message.text}
        </div>
      )}

      <div className="flex border-b gap-6">
        <button
          type="button"
          onClick={() => { setActiveTab('profile'); setMessage({ type: '', text: '' }); }}
          className={`pb-3 text-sm font-bold transition-all border-b-2 ${activeTab === 'profile' ? 'border-primary text-primary' : 'border-transparent text-muted-foreground'}`}
        >
          {i18n.profile}
        </button>
        <button
          type="button"
          onClick={() => { setActiveTab('security'); setMessage({ type: '', text: '' }); }}
          className={`pb-3 text-sm font-bold transition-all border-b-2 ${activeTab === 'security' ? 'border-primary text-primary' : 'border-transparent text-muted-foreground'}`}
        >
          {i18n.security}
        </button>
      </div>

      <div className="mt-8 max-w-xl">
        {activeTab === 'profile' ? (
          <form onSubmit={handleUpdateProfile} className="space-y-6 pt-2">
            <div className="space-y-2">
              <label htmlFor="settings-email" className="text-sm font-bold flex items-center gap-2">
                <Mail size={16} className="text-muted-foreground" />
                {i18n.email}
              </label>
              <div className="flex gap-2">
                <input
                  id="settings-email"
                  type="email"
                  value={email}
                  onChange={e => setEmail(e.target.value)}
                  readOnly={userData?.email_verified === 1 && !isChangingEmail}
                  className={`flex-1 p-2.5 border rounded-lg bg-background outline-none focus:ring-2 focus:ring-primary/20 ${userData?.email_verified && !isChangingEmail ? 'opacity-70 cursor-not-allowed bg-muted/30' : ''}`}
                />
                {userData?.email_verified && !isChangingEmail ? (
                  <div className="flex gap-2">
                    <span className="flex items-center gap-1 px-3 py-1 bg-green-500/10 text-green-600 text-sm font-bold rounded-lg border border-green-500/20">
                      <ShieldCheck size={14} /> {i18n.verified}
                    </span>
                    <button
                      type="button"
                      onClick={() => setIsChangingEmail(true)}
                      className="px-3 py-1.5 bg-secondary text-secondary-foreground text-sm font-bold rounded-lg border hover:bg-secondary/80"
                    >
                      {i18n.change}
                    </button>
                  </div>
                ) : (
                  <div className="flex gap-2">
                    {isChangingEmail && (
                      <button
                        type="button"
                        onClick={() => {
                          setIsChangingEmail(false);
                          setEmail(userData?.email || '');
                        }}
                        className="px-3 py-1.5 bg-muted text-muted-foreground text-sm font-bold rounded-lg border hover:bg-muted/80"
                      >
                        {i18n.cancel}
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={handleSendBindLink}
                      disabled={countdown > 0 || sendingLink}
                      className={`px-4 py-1.5 text-sm font-bold rounded-lg border transition-all ${
                        countdown > 0 || sendingLink
                          ? 'bg-muted text-muted-foreground cursor-not-allowed'
                          : 'bg-primary/10 text-primary border-primary/20 hover:bg-primary/20'
                      }`}
                    >
                      {sendingLink ? i18n.sending : (countdown > 0 ? interpolateMessages(i18n.cooldown, { s: countdown.toString() }) : i18n.sendLink)}
                    </button>
                  </div>
                )}
              </div>

              <p className="text-sm text-muted-foreground">{i18n.emailHint}</p>
            </div>

            <div className="space-y-4 pt-4 border-t">
              <div className="space-y-2">
                <label htmlFor="settings-security-question" className="text-sm font-bold">{i18n.securityQuestion}</label>
                <input
                  id="settings-security-question"
                  type="text"
                  value={securityData.question}
                  onChange={e => setSecurityData({ ...securityData, question: e.target.value })}
                  placeholder={i18n.questionPlaceholder}
                  className="w-full p-2.5 border rounded-lg bg-background outline-none focus:ring-2 focus:ring-primary/20"
                />
              </div>
              <div className="space-y-2">
                <label htmlFor="settings-security-answer" className="text-sm font-bold">{i18n.securityAnswer}</label>
                <input
                  id="settings-security-answer"
                  type="password"
                  value={securityData.answer}
                  onChange={e => setSecurityData({ ...securityData, answer: e.target.value })}
                  placeholder={i18n.answerPlaceholder}
                  className="w-full p-2.5 border rounded-lg bg-background outline-none focus:ring-2 focus:ring-primary/20"
                />
                <p className="text-sm text-muted-foreground">{i18n.securityHint}</p>
              </div>
            </div>

            <button type="submit" disabled={loading} className="px-8 py-2.5 bg-primary text-white rounded-lg font-bold text-sm shadow-lg shadow-primary/20 hover:bg-primary/90 transition-all">
              {loading ? i18n.saving : i18n.saveChanges}
            </button>
          </form>
        ) : (
          <form onSubmit={handleUpdatePassword} className="space-y-6 pt-2">
             <div className="space-y-4">
               <h3 className="text-sm font-bold flex items-center gap-2 mb-4">
                 <Lock size={16} className="text-muted-foreground" />
                 {i18n.changePassword}
               </h3>

                <div className="space-y-2">
                   <label htmlFor="settings-current-password" className="text-sm font-bold">{i18n.currentPassword}</label>
                     <PasswordInput
                     id="settings-current-password"
                     required
                     value={passwordData.current}
                     onChange={(e: ChangeEvent<HTMLInputElement>) => setPasswordData({ ...passwordData, current: e.target.value })}
                     inputClassName="rounded-lg focus:ring-primary/20"
                   />
                </div>

                <div className="space-y-2">
                   <label htmlFor="settings-new-password" className="text-sm font-bold">{i18n.newPassword}</label>
                   <PasswordInput
                     id="settings-new-password"
                     required
                     value={passwordData.new}
                     onChange={(e: ChangeEvent<HTMLInputElement>) => setPasswordData({ ...passwordData, new: e.target.value })}
                     inputClassName="rounded-lg focus:ring-primary/20"
                   />

                  {passwordData.new && (
                     <div className="space-y-1.5 mt-2">
                       <div className="flex justify-between items-center text-sm font-bold uppercase tracking-wider">
                         <span className="text-muted-foreground">{i18n.strength}</span>
                         <span className={strengthColor}>{strengthLabel}</span>
                       </div>
                        <PasswordStrengthMeter
                          password={passwordData.new}
                          className="h-1 px-0"
                          segments={[1, 2, 3, 4]}
                          inactiveBarClassName="bg-muted"
                          getActiveBarClassName={() => strengthBg ?? 'bg-muted'}
                        />
                     </div>
                   )}
                </div>

                <div className="space-y-2">
                   <label htmlFor="settings-confirm-password" className="text-sm font-bold">{i18n.confirmPassword}</label>
                   <PasswordInput
                     id="settings-confirm-password"
                     required
                     value={passwordData.confirm}
                     onChange={(e: ChangeEvent<HTMLInputElement>) => setPasswordData({ ...passwordData, confirm: e.target.value })}
                     inputClassName="rounded-lg focus:ring-primary/20"
                   />
                </div>
             </div>

              <button type="submit" disabled={loading} className="px-8 py-2.5 bg-primary text-white rounded-lg font-bold text-sm shadow-lg shadow-primary/20 hover:bg-primary/90 transition-all">
                 {loading ? i18n.saving : i18n.saveChanges}
              </button>
          </form>
        )}
      </div>
    </div>
  );
}
