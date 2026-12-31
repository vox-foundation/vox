import { describe, it, expect, vi } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { ChatTurnEventRow } from './ChatTurnEventRow';
import type { TurnEventDto } from '../../../types/dashboard';
import quickOk from '../../../../e2e/fixtures/research-trace/quick-ok.json';

describe('ChatTurnEventRow', () => {
  it('renders a chip naming the activated skill', () => {
    render(<ChatTurnEventRow event={{ kind: 'skill_activated', skill_id: 'ponytail' }} />);
    expect(screen.getByTestId('chat-turn-event-row')).toHaveTextContent('ponytail');
  });

  it('calls onExcludeSkill with the skill id when "not this one" is clicked', () => {
    const onExcludeSkill = vi.fn();
    render(
      <ChatTurnEventRow
        event={{ kind: 'skill_activated', skill_id: 'ponytail' }}
        onExcludeSkill={onExcludeSkill}
      />,
    );
    fireEvent.click(screen.getByText('not this one'));
    expect(onExcludeSkill).toHaveBeenCalledWith('ponytail');
  });

  it('does not offer exclusion for an unresolved ("unknown") skill id', () => {
    const onExcludeSkill = vi.fn();
    render(
      <ChatTurnEventRow
        event={{ kind: 'skill_activated', skill_id: 'unknown' }}
        onExcludeSkill={onExcludeSkill}
      />,
    );
    expect(screen.queryByText('not this one')).not.toBeInTheDocument();
  });

  it('renders the research trace panel for research_trace events', () => {
    render(<ChatTurnEventRow event={quickOk.reply.events[0] as TurnEventDto} />);
    expect(screen.getByTestId('research-trace')).toHaveAttribute('data-mode', 'quick');
  });

  it('renders without throwing on an unrecognized event kind', () => {
    const unknownEvent = { kind: 'some_future_kind_the_ui_has_never_seen' } as TurnEventDto;
    expect(() => render(<ChatTurnEventRow event={unknownEvent} />)).not.toThrow();
    expect(screen.queryByTestId('chat-turn-event-row')).not.toBeInTheDocument();
  });

  it('renders a verified receipt chip for a verified tool_receipt event', () => {
    render(
      <ChatTurnEventRow
        event={{
          kind: 'tool_receipt',
          tool: 'vox_git_status',
          receipt_id: '01920000-aaaa-7bbb-8ccc-000000000001',
          verified: true,
          fulfilled: true,
        }}
      />,
    );
    const row = screen.getByTestId('chat-turn-receipt-row');
    expect(row).toHaveTextContent('vox_git_status');
    expect(row).toHaveTextContent('verified');
    expect(row).toHaveAttribute('data-verified', 'true');
    expect(row).toHaveAttribute('title', 'receipt 01920000-aaaa-7bbb-8ccc-000000000001');
    expect(row).toHaveTextContent('01920000');
  });

  it('renders an unverified receipt chip when verified is false', () => {
    render(
      <ChatTurnEventRow
        event={{
          kind: 'tool_receipt',
          tool: 'vox_skill_list',
          receipt_id: '01920000-aaaa-7bbb-8ccc-000000000002',
          verified: false,
          fulfilled: true,
        }}
      />,
    );
    const row = screen.getByTestId('chat-turn-receipt-row');
    expect(row).toHaveTextContent('vox_skill_list');
    expect(row).toHaveTextContent('unverified');
    expect(row).toHaveAttribute('data-verified', 'false');
  });

  it('renders nothing when tool or receipt_id is missing or non-string', () => {
    const { container: c1 } = render(
      <ChatTurnEventRow
        event={{
          kind: 'tool_receipt',
          tool: 123 as unknown as string,
          receipt_id: '01920000-aaaa-7bbb-8ccc-000000000001',
        }}
      />,
    );
    expect(c1).toBeEmptyDOMElement();

    const { container: c2 } = render(
      <ChatTurnEventRow
        event={{
          kind: 'tool_receipt',
          receipt_id: '01920000-aaaa-7bbb-8ccc-000000000001',
        }}
      />,
    );
    expect(c2).toBeEmptyDOMElement();

    const { container: c3 } = render(
      <ChatTurnEventRow
        event={{
          kind: 'tool_receipt',
          tool: 'vox_git_status',
        }}
      />,
    );
    expect(c3).toBeEmptyDOMElement();
  });

  it('renders a claims chip with counts and flags when fabricated or unverified > 0', () => {
    render(
      <ChatTurnEventRow
        event={{
          kind: 'receipt_claims',
          valid: 2,
          fabricated: 1,
          unverified: 0,
        }}
      />,
    );
    const row = screen.getByTestId('chat-turn-claims-row');
    expect(row).toHaveTextContent('claims · 2 valid · 1 fabricated · 0 unverified');
    expect(row).toHaveAttribute('data-flagged', 'true');
  });

  it('renders a claims chip with data-flagged false when fabricated and unverified are 0', () => {
    render(
      <ChatTurnEventRow
        event={{
          kind: 'receipt_claims',
          valid: 3,
          fabricated: 0,
          unverified: 0,
        }}
      />,
    );
    const row = screen.getByTestId('chat-turn-claims-row');
    expect(row).toHaveTextContent('claims · 3 valid · 0 fabricated · 0 unverified');
    expect(row).toHaveAttribute('data-flagged', 'false');
  });

  it('renders nothing when claims counts are non-numeric or missing', () => {
    const { container: c1 } = render(
      <ChatTurnEventRow
        event={{
          kind: 'receipt_claims',
          valid: '2' as unknown as number,
          fabricated: 0,
          unverified: 0,
        }}
      />,
    );
    expect(c1).toBeEmptyDOMElement();

    const { container: c2 } = render(
      <ChatTurnEventRow
        event={{
          kind: 'receipt_claims',
          valid: 2,
          fabricated: undefined as unknown as number,
          unverified: 0,
        }}
      />,
    );
    expect(c2).toBeEmptyDOMElement();

    const { container: c3 } = render(
      <ChatTurnEventRow
        event={{
          kind: 'receipt_claims',
          valid: 2,
          fabricated: 0,
          unverified: NaN,
        }}
      />,
    );
    expect(c3).toBeEmptyDOMElement();
  });

  it('expands delegation_spawned details and navigates to sub-agents', () => {
    const onNavigate = vi.fn();
    render(
      <ChatTurnEventRow
        event={{
          kind: 'delegation_spawned',
          tool: 'vox_submit_task',
          agent_id: 3,
          task_id: 812,
        }}
        onNavigate={onNavigate}
      />,
    );

    const toggle = screen.getByTestId('chat-turn-delegation-toggle');
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    expect(toggle).not.toHaveAttribute('aria-controls');
    expect(screen.queryByTestId('chat-turn-delegation-inspector')).not.toBeInTheDocument();

    fireEvent.click(toggle);
    const inspector = screen.getByTestId('chat-turn-delegation-inspector');
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    expect(toggle).toHaveAttribute('aria-controls', inspector.id);
    expect(inspector.id).not.toBe('');
    expect(inspector).toHaveTextContent('agent: 3');
    expect(inspector).toHaveTextContent('task: 812');
    expect(inspector).toHaveTextContent('tool: vox_submit_task');

    fireEvent.click(screen.getByRole('button', { name: 'Open in Sub-Agents' }));
    expect(onNavigate).toHaveBeenCalledWith('sub-agents');

    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    expect(toggle).not.toHaveAttribute('aria-controls');
    expect(screen.queryByTestId('chat-turn-delegation-inspector')).not.toBeInTheDocument();
  });

  it('omits optional task_id and Open in Sub-Agents button when absent', () => {
    render(
      <ChatTurnEventRow
        event={{
          kind: 'delegation_spawned',
          tool: 'vox_submit_task',
          agent_id: 5,
        }}
      />,
    );

    fireEvent.click(screen.getByTestId('chat-turn-delegation-toggle'));
    const inspector = screen.getByTestId('chat-turn-delegation-inspector');
    expect(inspector).toHaveTextContent('agent: 5');
    expect(inspector).toHaveTextContent('tool: vox_submit_task');
    expect(inspector).not.toHaveTextContent('task:');
    expect(screen.queryByRole('button', { name: 'Open in Sub-Agents' })).not.toBeInTheDocument();
  });

  it('expands receipt_claims with an honest fallback when no per-claim breakdown is present', () => {
    render(
      <ChatTurnEventRow
        event={{
          kind: 'receipt_claims',
          valid: 2,
          fabricated: 1,
          unverified: 0,
        }}
      />,
    );

    const toggle = screen.getByTestId('chat-turn-claims-toggle');
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    expect(toggle).not.toHaveAttribute('aria-controls');
    expect(screen.queryByTestId('chat-turn-claims-inspector')).not.toBeInTheDocument();

    fireEvent.click(toggle);
    const inspector = screen.getByTestId('chat-turn-claims-inspector');
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    expect(toggle).toHaveAttribute('aria-controls', inspector.id);
    expect(inspector.id).not.toBe('');
    expect(inspector).toHaveTextContent('valid: 2');
    expect(inspector).toHaveTextContent('fabricated: 1');
    expect(inspector).toHaveTextContent('unverified: 0');
    expect(inspector).toHaveTextContent('No per-claim breakdown captured for this turn.');

    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    expect(toggle).not.toHaveAttribute('aria-controls');
    expect(screen.queryByTestId('chat-turn-claims-inspector')).not.toBeInTheDocument();
  });

  it('renders claims and verdicts entries inside receipt_claims inspector when present', () => {
    render(
      <ChatTurnEventRow
        event={{
          kind: 'receipt_claims',
          valid: 1,
          fabricated: 1,
          unverified: 1,
          claims: ['claim-alpha', { id: 'c2', text: 'edited file.rs' }],
          verdicts: [{ claim_id: 'c2', status: 'fabricated' }],
        }}
      />,
    );

    fireEvent.click(screen.getByTestId('chat-turn-claims-toggle'));
    const inspector = screen.getByTestId('chat-turn-claims-inspector');
    expect(inspector).toHaveTextContent('valid: 1');
    expect(inspector).toHaveTextContent('fabricated: 1');
    expect(inspector).toHaveTextContent('unverified: 1');
    expect(inspector).toHaveTextContent('claim-alpha');
    expect(inspector).toHaveTextContent('edited file.rs');
    expect(inspector).toHaveTextContent('fabricated');
    expect(inspector).toHaveTextContent('c2');
    expect(inspector).not.toHaveTextContent('No per-claim breakdown captured for this turn.');
  });

  it('expands tool_receipt with aria-controls and safely formats circular args', () => {
    const circular: Record<string, unknown> = { path: 'src/lib.rs' };
    circular.self = circular;
    render(
      <ChatTurnEventRow
        sessionId="prop-session"
        event={{
          kind: 'tool_receipt',
          tool: 'vox_read_file',
          receipt_id: 'rec-safe-001',
          fulfilled: true,
          verified: true,
          duration_ms: 17,
          repository_id: 'repo-a',
          args: circular,
          result: 'ok output',
        }}
      />,
    );

    const toggle = screen.getByTestId('chat-turn-receipt-toggle');
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    expect(toggle).not.toHaveAttribute('aria-controls');

    fireEvent.click(toggle);
    const inspector = screen.getByTestId('chat-turn-receipt-inspector');
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    expect(toggle).toHaveAttribute('aria-controls', inspector.id);
    expect(inspector).toHaveTextContent('repo: repo-a');
    expect(inspector).toHaveTextContent('duration: 17ms');
    expect(inspector).toHaveTextContent('ok output');
  });
});


