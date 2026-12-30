import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { user } from '@/test/fixtures';

import AuthGate from './AuthGate';

const { apiMock, postMock, workspaceProps } = vi.hoisted(() => ({
  apiMock: vi.fn(),
  postMock: vi.fn(),
  workspaceProps: {
    current: null as null | {
      user: { name: string };
      onLogout: () => Promise<void>;
    },
  },
}));

vi.mock('@/lib/api', () => ({
  API_URL: 'http://localhost:8080',
  api: apiMock,
  post: postMock,
}));

vi.mock('./WorkspaceApp', () => ({
  default: (props: {
    user: { name: string };
    onLogout: () => Promise<void>;
  }) => {
    workspaceProps.current = props;
    return <div>Workspace ready for {props.user.name}</div>;
  },
}));

function loginResponse() {
  return {
    user,
    token: 'session-token',
    expires_at: '2999-01-01T00:00:00Z',
  };
}

describe('AuthGate', () => {
  beforeEach(() => {
    apiMock.mockReset();
    postMock.mockReset();
    workspaceProps.current = null;
  });

  it('creates the first administrator during setup', async () => {
    apiMock.mockResolvedValue({
      initialized: false,
      authenticated: false,
      user: null,
    });
    postMock.mockResolvedValue(loginResponse());
    render(<AuthGate />);

    expect(
      await screen.findByText('Create the administrator account')
    ).toBeTruthy();
    fireEvent.change(screen.getByLabelText('Your name'), {
      target: { value: user.name },
    });
    fireEvent.change(screen.getByLabelText('Email'), {
      target: { value: user.email },
    });
    fireEvent.change(screen.getByLabelText('Password'), {
      target: { value: 'admin-password' },
    });
    fireEvent.click(
      screen.getByRole('button', { name: 'Create workspace account' })
    );

    expect(postMock).toHaveBeenCalledWith('/api/auth/setup', {
      name: user.name,
      email: user.email,
      password: 'admin-password',
    });
    expect(
      await screen.findByText(`Workspace ready for ${user.name}`)
    ).toBeTruthy();
  });

  it('signs in and surfaces authentication failures', async () => {
    apiMock.mockResolvedValue({
      initialized: true,
      authenticated: false,
      user: null,
    });
    postMock
      .mockRejectedValueOnce(new Error('invalid credentials'))
      .mockResolvedValueOnce(loginResponse());
    render(<AuthGate />);

    expect(await screen.findByText('Sign in to your workspace')).toBeTruthy();
    fireEvent.change(screen.getByLabelText('Email'), {
      target: { value: user.email },
    });
    fireEvent.change(screen.getByLabelText('Password'), {
      target: { value: 'wrong-password' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Sign in' }));
    expect(await screen.findByText('invalid credentials')).toBeTruthy();

    fireEvent.change(screen.getByLabelText('Password'), {
      target: { value: 'admin-password' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Sign in' }));
    expect(
      await screen.findByText(`Workspace ready for ${user.name}`)
    ).toBeTruthy();
    expect(postMock).toHaveBeenLastCalledWith('/api/auth/login', {
      email: user.email,
      password: 'admin-password',
    });
  });

  it('renders an authenticated workspace and signs out', async () => {
    apiMock.mockResolvedValue({ initialized: true, authenticated: true, user });
    postMock.mockResolvedValue(undefined);
    render(<AuthGate />);

    expect(
      await screen.findByText(`Workspace ready for ${user.name}`)
    ).toBeTruthy();
    expect(workspaceProps.current).not.toBeNull();
    await act(async () => {
      await workspaceProps.current?.onLogout();
    });
    expect(postMock).toHaveBeenCalledWith('/api/auth/logout', {});
    expect(await screen.findByText('Sign in to your workspace')).toBeTruthy();
  });

  it('shows API failures and retries status loading', async () => {
    apiMock
      .mockRejectedValueOnce(new Error('offline'))
      .mockResolvedValueOnce({ initialized: true, authenticated: true, user });
    render(<AuthGate />);

    expect(await screen.findByText('OpenPM API unavailable')).toBeTruthy();
    expect(screen.getByText(/offline/)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Retry' }));
    expect(
      await screen.findByText(`Workspace ready for ${user.name}`)
    ).toBeTruthy();
    expect(apiMock).toHaveBeenCalledTimes(2);
  });
});
