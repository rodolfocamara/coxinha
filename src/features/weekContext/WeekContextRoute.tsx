import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui';
import { useWeekContext } from './useWeekContext';
import { WeekInput } from './WeekInput';
import { WeekReview } from './WeekReview';
import './weekContext.css';

/** `/week` (spec 0138): tell the app about the week, review, then save. */
export function WeekContextRoute({ today }: { today?: Date }) {
  const { t } = useTranslation();
  const k = (key: string, options?: Record<string, unknown>) => t(`weekContext.${key}`, options);
  const navigate = useNavigate();
  const state = useWeekContext(today);
  const home = () => void navigate({ to: '/' });

  return (
    <div className="cx-week">
      <div className="cx-week-wrap">
        <h1 className="cx-week-title-h1">{k('title')}</h1>
        <p className="cx-week-lede">
          {state.phase === 'input'
            ? k('lede')
            : state.phase === 'done'
              ? k('done.lede')
              : k('review.lede')}
        </p>
        {state.phase === 'input' && <WeekInput state={state} onSkip={home} />}
        {(state.phase === 'review' || state.phase === 'saving') && (
          <WeekReview state={state} onDiscard={home} />
        )}
        {state.phase === 'done' && state.saved && (
          <div className="cx-week-done" role="status">
            <p>
              {k('done.summary', {
                activities: state.saved.activities,
                people: state.saved.people,
                links: state.saved.links,
              })}
            </p>
            <div className="cx-week-actions">
              <Button onClick={() => void navigate({ to: '/people' })}>{k('done.people')}</Button>
              <Button onClick={() => void navigate({ to: '/workspace' })}>
                {k('done.workspace')}
              </Button>
              <Button variant="primary" onClick={home}>
                {k('done.home')}
              </Button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
