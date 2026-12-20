import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { member, memberUser, secondMember, user, viewerUser } from '@/test/fixtures';

import UsersView from './UsersView';

const { apiMock, postMock, patchMock, removeMock } = vi.hoisted(() => ({
  apiMock: vi.fn(),
  postMock: vi.fn(),
  patchMock: vi.fn(),
  removeMock: vi.fn(),
}));

vi.mock('@/lib/api', () => ({
  api: apiMock,
  post: postMock,
  patch: patchMock,
  remove: removeMock,
}));

function renderView() {
  return render(
    <UsersView members={[member, secondMember]} currentUser={user} />
  );
}

describe('UsersView', () => {
  beforeEach(() => {
    apiMock.mockReset();
    postMock.mockReset();
    patchMock.mockReset();
    removeMock.mockReset();
    apiMock.mockResolvedValue([user, memberUser, viewerUser]);
    postMock.mockResolvedValue(memberUser);
    patchMock.mockResolvedValue(memberUser);
    removeMock.mockResolvedValue(undefined);
  });

  it('loads users and renders roles, links and ownership state', async () => {
    renderView();

    expect((await screen.findAllByText('Grace Hopper')).length).toBeGreaterThan(0);
    expect(screen.getByText('viewer@example.com')).toBeTruthy();
    expect(screen.getByText('(you)')).toBeTruthy();
    expect(screen.getAllByText('admin').length).toBeGreaterThan(0);
    expect(screen.getAllByText('member').length).toBeGreaterThan(0);
    expect(screen.getAllByText('viewer').length).toBeGreaterThan(0);
    expect(screen.getAllByText('Ada Lovelace').length).toBeGreaterThan(0);
    expect(
      screen.getByRole('button', { name: `Delete ${user.name}` })
    ).toHaveProperty('disabled', true);
  });

  it('creates a user account with role and member link', async () => {
    renderView();
    await screen.findByText('grace@example.com');

    fireEvent.click(screen.getByRole('button', { name: /Invite user/ }));
    fireEvent.change(screen.getByLabelText('Name'), {
      target: { value: 'New Teammate' },
    });
    fireEvent.change(screen.getByLabelText('Email'), {
      target: { value: 'new@example.com' },
    });
    fireEvent.change(screen.getByLabelText('Password'), {
      target: { value: 'new-password' },
    });
    fireEvent.change(screen.getByLabelText('Workspace role'), {
      target: { value: 'member' },
    });
    fireEvent.change(screen.getByLabelText('Linked team member'), {
      target: { value: secondMember.id },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create user' }));

    await waitFor(() =>
      expect(postMock).toHaveBeenCalledWith('/api/auth/users', {
        name: 'New Teammate',
        email: 'new@example.com',
        role: 'member',
        member_id: secondMember.id,
        password: 'new-password',
      })
    );
    await waitFor(() => expect(apiMock).toHaveBeenCalledTimes(2));
  });

  it('edits a user and only sends a password when resetting one', async () => {
    renderView();
    await screen.findByText('grace@example.com');

    fireEvent.click(
      screen.getByRole('button', { name: `Edit ${memberUser.name}` })
    );
    fireEvent.change(screen.getByLabelText('Workspace role'), {
      target: { value: 'viewer' },
    });
    fireEvent.change(screen.getByLabelText('Reset password (optional)'), {
      target: { value: 'reset-password' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Save user' }));

    await waitFor(() =>
      expect(patchMock).toHaveBeenCalledWith(
        `/api/auth/users/${memberUser.id}`,
        expect.objectContaining({
          role: 'viewer',
          password: 'reset-password',
          member_id: secondMember.id,
        })
      )
    );
  });

  it('deletes users after confirmation and surfaces failures', async () => {
    vi.spyOn(window, 'confirm').mockReturnValue(true);
    renderView();
    await screen.findByText('grace@example.com');

    fireEvent.click(
      screen.getByRole('button', { name: `Delete ${memberUser.name}` })
    );
    await waitFor(() =>
      expect(removeMock).toHaveBeenCalledWith(`/api/auth/users/${memberUser.id}`)
    );
    await waitFor(() => expect(apiMock).toHaveBeenCalledTimes(2));

    removeMock.mockRejectedValueOnce(new Error('delete failed'));
    fireEvent.click(
      screen.getByRole('button', { name: `Delete ${viewerUser.name}` })
    );
    expect(await screen.findByText('delete failed')).toBeTruthy();
  });

  it('shows load errors and empty states', async () => {
    apiMock.mockReset();
    apiMock.mockRejectedValueOnce(new Error('forbidden'));
    const { unmount } = renderView();
    expect(await screen.findByText('forbidden')).toBeTruthy();
    unmount();

    apiMock.mockReset();
    apiMock.mockResolvedValue([]);
    renderView();
    expect(await screen.findByText('No users')).toBeTruthy();
  });
});
