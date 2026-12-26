import { describe, it, expect, vi } from 'vitest';
import { act, render, screen, fireEvent } from '@testing-library/react';
import {
  ChatCvFlywheelReceipt,
  CV_FLYWHEEL_LATEST_EVENT,
  CV_FLYWHEEL_PLUS_ONE_EVENT,
  CV_FLYWHEEL_PROMOTE_EVENT,
  sanitizeFrameDataUri,
} from './ChatCvFlywheelReceipt';
import { ChatExecutionRail } from './ChatExecutionRail';

describe('ChatCvFlywheelReceipt', () => {
  it('renders pass badge, before/after wipe loupe, and dispatches +1 CV Pass and Promote Baseline events', () => {
    const plusOneListener = vi.fn();
    const promoteListener = vi.fn();
    window.addEventListener(CV_FLYWHEEL_PLUS_ONE_EVENT, plusOneListener);
    window.addEventListener(CV_FLYWHEEL_PROMOTE_EVENT, promoteListener);

    const onPlusOnePass = vi.fn();
    const onPromoteBaseline = vi.fn();
    render(
      <ChatCvFlywheelReceipt
        event={{
          kind: 'cv_flywheel_verdict',
          surface_id: 'workbench',
          passes_run: 2,
          max_passes: 3,
          visual_before_score: 0.78,
          visual_after_score: 0.96,
          visual_delta: 0.18,
          estimated_psnr_db: 33.2,
          converged: true,
          promote_baseline_eligible: true,
          model: 'acme/widget-5.5',
        }}
        onPlusOnePass={onPlusOnePass}
        onPromoteBaseline={onPromoteBaseline}
      />,
    );

    expect(screen.getByTestId('chat-cv-flywheel-verdict')).toHaveAttribute('data-converged', 'true');
    expect(screen.getByTestId('cv-flywheel-pass-badge')).toHaveTextContent('2/3 passes');
    expect(screen.getByTestId('cv-flywheel-wipe-loupe')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('cv-flywheel-plus-one-pass'));
    expect(onPlusOnePass).toHaveBeenCalledWith('workbench');
    expect(plusOneListener).toHaveBeenCalledTimes(1);

    const promoteBtn = screen.getByTestId('cv-flywheel-promote-baseline');
    expect(promoteBtn).toBeEnabled();
    fireEvent.click(promoteBtn);
    expect(onPromoteBaseline).toHaveBeenCalledWith('workbench');
    expect(promoteListener).toHaveBeenCalledTimes(1);

    window.removeEventListener(CV_FLYWHEEL_PLUS_ONE_EVENT, plusOneListener);
    window.removeEventListener(CV_FLYWHEEL_PROMOTE_EVENT, promoteListener);
  });

  it('disables Promote Baseline when pass did not reach convergence', () => {
    render(
      <ChatCvFlywheelReceipt
        event={{
          kind: 'cv_flywheel_pass',
          surface_id: 'Card',
          pass: 1,
          max_passes: 2,
          stage: 'stage1_dom',
          status: 'fail',
          visual_score: 0.35,
          converged: false,
        }}
      />,
    );

    expect(screen.getByTestId('chat-cv-flywheel-pass')).toHaveAttribute('data-converged', 'false');
    expect(screen.getByTestId('cv-flywheel-promote-baseline')).toBeDisabled();
  });

  it('blocks SSRF http/https/file URIs and SVG data URIs while allowing base64 PNG/JPEG/WebP', () => {
    const validPng =
      'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYGAAAAAEAAEnNCcKAAAAAElFTkSuQmCC';
    expect(sanitizeFrameDataUri('http://127.0.0.1:8000/ssrf.png')).toBeNull();
    expect(sanitizeFrameDataUri('https://attacker.example/pixel.png')).toBeNull();
    expect(sanitizeFrameDataUri('file:///etc/passwd')).toBeNull();
    expect(sanitizeFrameDataUri('javascript:alert(1)')).toBeNull();
    expect(sanitizeFrameDataUri('data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=')).toBeNull();
    expect(sanitizeFrameDataUri(validPng)).toBe(validPng);

    const { container, rerender } = render(
      <ChatCvFlywheelReceipt
        event={{
          kind: 'cv_flywheel_verdict',
          surface_id: 'workbench',
          passes_run: 2,
          max_passes: 2,
          visual_before_score: 0.75,
          visual_after_score: 0.95,
          visual_delta: 0.2,
          estimated_psnr_db: 32.0,
          converged: true,
          promote_baseline_eligible: true,
          before_frame_uri: 'http://127.0.0.1:8000/ssrf.png',
          after_frame_uri: 'data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=',
        }}
      />,
    );
    expect(container.querySelectorAll('img')).toHaveLength(0);

    // Wipe overlay preserves 100% width with clip-path inset instead of horizontal squishing (`SEC-W15`).
    const wipeAfter = screen.getByTestId('cv-flywheel-wipe-after');
    expect(wipeAfter.style.clipPath).toMatch(/^inset\(0(px)? 38% 0(px)? 0(px)?\)$/);

    rerender(
      <ChatCvFlywheelReceipt
        event={{
          kind: 'cv_flywheel_verdict',
          surface_id: 'workbench',
          passes_run: 2,
          max_passes: 2,
          visual_before_score: 0.75,
          visual_after_score: 0.95,
          visual_delta: 0.2,
          estimated_psnr_db: 32.0,
          converged: true,
          promote_baseline_eligible: true,
          before_frame_uri: validPng,
          after_frame_uri: validPng,
        }}
      />,
    );
    expect(container.querySelectorAll('img')).toHaveLength(2);
  });

  it('hides action footer in compact mode unless handlers are wired, and ExecutionRail handles session reset + actions', () => {
    const { rerender } = render(
      <ChatExecutionRail tasks={[]} sessionId="sess-a" />,
    );

    // Broadcast live receipt for sess-a -> compact receipt renders without dead footer buttons
    act(() => {
      window.dispatchEvent(
        new CustomEvent(CV_FLYWHEEL_LATEST_EVENT, {
          detail: {
            kind: 'cv_flywheel_verdict',
            session_id: 'sess-a',
            surface_id: 'GsdStudio',
            passes_run: 2,
            max_passes: 2,
            visual_before_score: 0.8,
            visual_after_score: 0.96,
            visual_delta: 0.16,
            estimated_psnr_db: 33.0,
            converged: true,
            promote_baseline_eligible: true,
          },
        }),
      );
    });
    expect(screen.getByTestId('chat-cv-flywheel-verdict')).toBeInTheDocument();
    expect(screen.queryByTestId('cv-flywheel-plus-one-pass')).toBeNull();

    // Firing +1 CV Pass and Promote Baseline updates rail acknowledgement & promoted badge
    const promptListener = vi.fn();
    window.addEventListener('vox:dispatch-prompt', promptListener);
    act(() => {
      window.dispatchEvent(
        new CustomEvent(CV_FLYWHEEL_PLUS_ONE_EVENT, {
          detail: { surfaceId: 'GsdStudio', sessionId: 'sess-a' },
        }),
      );
    });
    expect(promptListener).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId('cv-flywheel-rail-notice')).toHaveTextContent(
      'Queued +1 CV pass prompt for GsdStudio',
    );

    act(() => {
      window.dispatchEvent(
        new CustomEvent(CV_FLYWHEEL_PROMOTE_EVENT, {
          detail: { surfaceId: 'GsdStudio', sessionId: 'sess-a' },
        }),
      );
    });
    expect(screen.getByTestId('cv-flywheel-promoted-badge')).toBeInTheDocument();
    expect(screen.getByTestId('cv-flywheel-rail-notice')).toHaveTextContent(
      'Baseline promoted for GsdStudio',
    );
    window.removeEventListener('vox:dispatch-prompt', promptListener);

    // Switching sessions clears liveCvReceipt and notice (`SEC-W15`)
    rerender(<ChatExecutionRail tasks={[]} sessionId="sess-b" />);
    expect(screen.queryByTestId('chat-cv-flywheel-verdict')).toBeNull();
    expect(screen.queryByTestId('cv-flywheel-rail-notice')).toBeNull();
  });
});
